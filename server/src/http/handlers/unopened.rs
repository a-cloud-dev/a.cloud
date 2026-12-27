use acloud_api::UnopenedFile;
use acloud_core::Cloud;
use acloud_platform::Giving;
use acloud_runtime::{Caller, Identity};
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::http::Result;
use crate::http::handlers::plugin_choices::{gifts, refused};
use crate::http::handlers::plugin_pages::VIEW;
use crate::services::opening::{AppList, file_at, openings};

pub(crate) async fn unopened(
    cloud: &Cloud,
    plugin: &str,
    caller: &Caller,
    address: &str,
) -> Result<Option<Response>> {
    let Identity::User(person) = &caller.identity else {
        return Ok(None);
    };
    let Ok(person) = person.parse() else {
        return Ok(None);
    };
    let found = openings(cloud, caller.clone(), &AppList::new(), "en").await?;
    let Some(opening) = found.into_iter().find(|one| one.app.id == plugin) else {
        return Ok(None);
    };
    let mut named = opening.opens.iter();
    let Some(node) = named.find_map(|one| file_at(&one.path, address)) else {
        return Ok(None);
    };
    let by = Giving {
        scope: caller.scope.as_str(),
        tenant: caller.tenant.as_str(),
        plugin,
        person,
    };
    let entry = gifts(cloud).unopened(by, caller.zone.as_str(), node).await;
    let entry = entry.map_err(refused)?;
    let Some(entry) = entry.filter(|entry| opening.is_address_of(entry, address)) else {
        return Ok(None);
    };
    let file = UnopenedFile {
        app: plugin.to_owned(),
        file: node,
        name: entry.name,
        address: address.to_owned(),
    };
    let page = inertia::render(VIEW, props! { unopened => inertia::always(file) });
    Ok(Some(page.into_response()))
}
