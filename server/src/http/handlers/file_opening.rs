use acloud_core::Cloud;
use acloud_core::capabilities::{DefaultFor, FileGrant, Giving};
use acloud_core::files::{Condition, Entry, Put};
use acloud_core::plugins::AssetVariant;
use acloud_files::blobs::BlobStream;
use acloud_plugins::OpensSection;
use acloud_runtime::Caller;
use axum::Extension;
use axum::http::HeaderMap;
use laravel::prelude::*;

use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::handlers::plugin_choices::{capabilities, refused};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::opening::{AppList, Opening, extension_of, openings};
use crate::support::Account;
use crate::support::plugin_page::address;

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct OpenInput {
    #[validate(required)]
    app: String,
    #[serde(default)]
    always: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct NewInput {
    #[validate(required)]
    app: String,
    #[validate(required)]
    extension: String,
    #[validate(required, max_length(200))]
    name: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct DefaultInput {
    #[validate(required, max_length(16))]
    extension: String,
    app: Option<String>,
}

fn not_found() -> Failure {
    Failure::from(laravel::abort(404))
}

struct Person<'a> {
    caller: Caller,
    account: &'a Account,
}

impl Person<'_> {
    async fn opening(&self, cloud: &Cloud, app: &str) -> Result<Opening> {
        openings(cloud, self.caller.clone(), &AppList::new(), "en")
            .await?
            .into_iter()
            .find(|one| one.app.id == app)
            .ok_or_else(not_found)
    }

    fn default_for<'a>(&'a self, extension: &'a str) -> DefaultFor<'a> {
        DefaultFor {
            tenant: self.caller.tenant.as_str(),
            person: Some(self.account.user.id),
            extension,
            by: self.account.user.id,
        }
    }

    async fn open(&self, cloud: &Cloud, opening: &Opening, entry: &Entry) -> Result<Redirect> {
        let extension = extension_of(&entry.name);
        let sections: Vec<&OpensSection> =
            opening.sections_for(&extension, &entry.node.mime).collect();
        let path = sections.first().ok_or_else(not_found)?;
        let node = entry.node.id;
        let by = Giving {
            scope: self.caller.scope.as_str(),
            tenant: self.caller.tenant.as_str(),
            plugin: &opening.app.id,
            person: self.account.user.id,
        };
        let wanted = FileGrant {
            node,
            can_write: sections.iter().any(|one| one.write),
        };
        capabilities(cloud)
            .give_opened_file(by, wanted)
            .await
            .map_err(refused)?
            .ok_or_else(not_found)?;
        let path = path.path.replace("{file}", &node.to_string());
        let to = address(&opening.app.id, &path).ok_or_else(not_found)?;
        Ok(Redirect::to(to))
    }
}

pub(crate) async fn open(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(id): Params<i64>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    Valid(input): Valid<OpenInput>,
) -> Result<Redirect> {
    refuse_other_sites(&headers)?;
    let person = Person {
        caller: caller(&account, &zone),
        account: &account,
    };
    let opening = person.opening(&cloud, &input.app).await?;
    let entry = cloud.files.find(account.user.id, id).await?;
    let opened = person.open(&cloud, &opening, &entry).await?;
    let extension = extension_of(&entry.name);
    if input.always && !extension.is_empty() {
        capabilities(&cloud)
            .set_open_default(person.default_for(&extension), &input.app)
            .await
            .map_err(refused)?;
    }
    Ok(opened)
}

async fn template(cloud: &Cloud, scope: &str, opening: &Opening, path: &str) -> Result<BlobStream> {
    let digest = opening.assets_digest.as_deref().ok_or_else(not_found)?;
    let asset = cloud
        .plugins
        .live_asset(scope, &opening.app.id, digest, AssetVariant::Sealed, path)
        .await?
        .ok_or_else(not_found)?;
    let size = u64::try_from(asset.size).map_err(|_| not_found())?;
    Ok(cloud.blobs.read(&asset.blob_hash, 0..size).await?)
}

pub(crate) async fn create(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(folder): Params<i64>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    Valid(input): Valid<NewInput>,
) -> Result<Redirect> {
    refuse_other_sites(&headers)?;
    let person = Person {
        caller: caller(&account, &zone),
        account: &account,
    };
    let opening = person.opening(&cloud, &input.app).await?;
    let create = opening
        .creates
        .iter()
        .find(|one| one.extension == input.extension)
        .ok_or_else(not_found)?;
    let stream = template(
        &cloud,
        person.caller.scope.as_str(),
        &opening,
        &create.template,
    )
    .await?;
    let suffix = format!(".{}", create.extension);
    let label = match input.name.to_ascii_lowercase().ends_with(&suffix) {
        true => input.name.clone(),
        false => format!("{}{suffix}", input.name),
    };
    let name = cloud
        .files
        .unused_name(account.user.id, folder, &label)
        .await?;
    let (blob, ()) = cloud.files.blobs().store(stream, None, ()).await?;
    let mut put = Put::new(folder, name, blob);
    put.condition = Condition::MustNotExist;
    let written = cloud.files.put(account.user.id, put).await?;
    person.open(&cloud, &opening, &written.entry).await
}

pub(crate) async fn choose_default(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    Valid(input): Valid<DefaultInput>,
) -> Result<Redirect> {
    refuse_other_sites(&headers)?;
    let person = Person {
        caller: caller(&account, &zone),
        account: &account,
    };
    let wanted = person.default_for(&input.extension);
    let capabilities = capabilities(&cloud);
    match &input.app {
        Some(app) => {
            let opening = person.opening(&cloud, app).await?;
            if opening.sections_for(&input.extension, "").next().is_none() {
                return Err(not_found());
            }
            capabilities.set_open_default(wanted, app).await
        }
        None => capabilities.unset_open_default(wanted, None).await,
    }
    .map_err(refused)?;
    Ok(Redirect::back())
}
