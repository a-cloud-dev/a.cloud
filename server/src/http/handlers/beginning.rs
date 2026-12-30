use acloud_api::BegunFileView;
use acloud_core::Cloud;
use acloud_files::Entry;
use acloud_platform::{
    DefaultFor, FileGrant, FileOpeners, Giving, Host, Uploader, Whose, begin_key,
};
use acloud_plugins::Taken;
use acloud_rights::Error as CapabilityError;
use acloud_runtime::Caller;
use axum::Extension;
use axum::http::HeaderMap;
use laravel::prelude::*;

use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::handlers::plugin_choices::{gifts, refused};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::beginning::{Beginning, beginnings};
use crate::services::opening::AppList;
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct DefaultInput {
    #[validate(required, max_length(65))]
    what: String,
    app: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct FileInput {
    #[validate(required, max_length(65))]
    what: String,
    node: i64,
    from: Option<String>,
}

fn not_found() -> Failure {
    Failure::from(laravel::abort(404))
}

async fn beginning(cloud: &Cloud, caller: &Caller, app: &str, what: &str) -> Result<Beginning> {
    beginnings(cloud, caller.clone(), &AppList::new(), "en")
        .await?
        .into_iter()
        .find(|one| one.app.id == app && one.section(what).is_some())
        .ok_or_else(not_found)
}

pub(crate) async fn choose_default(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    Valid(input): Valid<DefaultInput>,
) -> Result<Redirect> {
    refuse_other_sites(&headers)?;
    let caller = caller(&account, &zone);
    let key = begin_key(&input.what);
    let wanted = DefaultFor {
        tenant: caller.tenant.as_str(),
        whose: Whose::Person(account.user.id),
        extension: &key,
    };
    let openers = FileOpeners::new(cloud.db.clone());
    match &input.app {
        Some(app) => {
            beginning(&cloud, &caller, app, &input.what).await?;
            openers.set(wanted, app).await
        }
        None => openers.unset(wanted, None).await,
    }
    .map_err(refused)?;
    Ok(Redirect::back())
}

struct Saving<'a> {
    cloud: &'a Cloud,
    caller: &'a Caller,
    app: &'a str,
    person: i64,
}

impl<'a> Saving<'a> {
    fn by(&self, plugin: &'a str) -> Giving<'a> {
        Giving {
            scope: self.caller.scope.as_str(),
            tenant: self.caller.tenant.as_str(),
            plugin,
            person: self.person,
        }
    }

    async fn link(&self, entry: &Entry) -> Result<BegunFileView> {
        let wanted = FileGrant {
            node: entry.node.id,
            can_write: false,
        };
        let given = gifts(self.cloud)
            .give_chosen(self.by(self.app), wanted)
            .await
            .map_err(refused)?
            .ok_or_else(|| refused(CapabilityError::Denied))?;
        Ok(BegunFileView {
            id: given.node.to_string(),
            is_copy: false,
        })
    }

    async fn copy(&self, entry: &Entry) -> Result<BegunFileView> {
        let host = laravel::resolve::<Host>().await?;
        let by = Uploader {
            tenant: self.caller.tenant.as_str(),
            plugin: self.app,
            user: self.person,
        };
        let copy = host.uploads.copy_of(by, entry).await.map_err(refused)?;
        Ok(BegunFileView {
            id: copy.id,
            is_copy: true,
        })
    }
}

pub(crate) async fn hand_over(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    Valid(input): Valid<FileInput>,
) -> Result<Json<BegunFileView>> {
    refuse_other_sites(&headers)?;
    let caller = caller(&account, &zone);
    let found = beginning(&cloud, &caller, &plugin, &input.what).await?;
    let field = found.section(&input.what).and_then(|one| one.file_field());
    let (_, wanted) = field.ok_or_else(not_found)?;
    let saving = Saving {
        cloud: &cloud,
        caller: &caller,
        app: &plugin,
        person: account.user.id,
    };
    let from = input.from.as_deref().map(|from| saving.by(from));
    let entry = gifts(&cloud)
        .handed_on(account.user.id, from, caller.zone.as_str(), input.node)
        .await
        .map_err(refused)?;
    let given = match wanted {
        Taken::Copies => saving.copy(&entry).await?,
        _ => saving.link(&entry).await?,
    };
    Ok(Json(given))
}
