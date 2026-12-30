use acloud_api::BegunFileView;
use acloud_core::Cloud;
use acloud_files::Entry;
use acloud_platform::{DefaultFor, FileOpeners, Giving, Host, Uploader, Whose, begin_key};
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
    #[validate(required, max_items(20))]
    nodes: Vec<i64>,
    from: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct BackInput {
    #[validate(max_items(20))]
    links: Vec<i64>,
    #[validate(max_items(20))]
    copies: Vec<String>,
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

    async fn link(&self, entries: &[Entry]) -> Result<Vec<BegunFileView>> {
        let gifts = gifts(self.cloud);
        let linked = gifts
            .link_begun(self.by(self.app), entries)
            .await
            .map_err(refused)?;
        Ok(linked
            .into_iter()
            .map(|(node, is_new)| BegunFileView {
                id: node.to_string(),
                is_copy: false,
                is_new,
            })
            .collect())
    }

    fn uploader(&self) -> Uploader<'a> {
        Uploader {
            tenant: self.caller.tenant.as_str(),
            plugin: self.app,
            user: self.person,
        }
    }

    async fn copy(&self, entries: &[Entry]) -> Result<Vec<BegunFileView>> {
        let host = laravel::resolve::<Host>().await?;
        let copies = host.uploads.copies_of(self.uploader(), entries);
        let copies = copies.await.map_err(refused)?;
        Ok(copies
            .into_iter()
            .map(|copy| BegunFileView {
                id: copy.id,
                is_copy: true,
                is_new: true,
            })
            .collect())
    }
}

pub(crate) async fn hand_over(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    Valid(input): Valid<FileInput>,
) -> Result<Json<Vec<BegunFileView>>> {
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
    let entries = gifts(&cloud)
        .handed_on(account.user.id, from, caller.zone.as_str(), &input.nodes)
        .await
        .map_err(refused)?;
    let given = match wanted {
        Taken::Copies => saving.copy(&entries).await?,
        _ => saving.link(&entries).await?,
    };
    Ok(Json(given))
}

pub(crate) async fn take_back(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(plugin): Params<String>,
    headers: HeaderMap,
    cloud: Inject<Cloud>,
    Valid(input): Valid<BackInput>,
) -> Result<StatusCode> {
    refuse_other_sites(&headers)?;
    let caller = caller(&account, &zone);
    let saving = Saving {
        cloud: &cloud,
        caller: &caller,
        app: &plugin,
        person: account.user.id,
    };
    for node in input.links {
        let taken = gifts(&cloud).take_back(saving.by(&plugin), node).await;
        match taken {
            Ok(()) | Err(CapabilityError::NotFound) => {}
            Err(error) => return Err(refused(error)),
        }
    }
    let host = laravel::resolve::<Host>().await?;
    for copy in &input.copies {
        let discarded = host.uploads.discard(saving.uploader(), copy).await;
        discarded.map_err(refused)?;
    }
    Ok(StatusCode::NO_CONTENT)
}
