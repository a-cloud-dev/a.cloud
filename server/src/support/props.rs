use crate::support::groups_of;
use acloud_people::groups::Which;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use acloud_api::{GroupView, TeamFolderView};
use acloud_core::Cloud;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::inertia::{self, Props};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::OnceCell;

use crate::http::Result;
use crate::support::views;

const STAMP_BYTES: usize = 12;

type Load = Pin<Box<dyn Future<Output = Result<Value>> + Send>>;

struct Data {
    load: Mutex<Option<Load>>,
    value: OnceCell<Value>,
}

pub(crate) fn lazy_page(
    names: &[&'static str],
    load: impl Future<Output = Result<Value>> + Send + 'static,
) -> Props {
    let data = Arc::new(Data {
        load: Mutex::new(Some(Box::pin(load))),
        value: OnceCell::new(),
    });
    names.iter().fold(Props::new(), |props, &name| {
        let data = Arc::clone(&data);
        props.with(name, inertia::lazy(async move || part(&data, name).await))
    })
}

async fn part(data: &Data, name: &str) -> laravel::Result<Value> {
    let value = data.value.get_or_try_init(|| loaded(data)).await?;
    value
        .get(name)
        .cloned()
        .ok_or_else(|| laravel::Error::new(500, std::io::Error::other("a prop was not loaded")))
}

async fn loaded(data: &Data) -> laravel::Result<Value> {
    let load = data
        .load
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    match load {
        Some(load) => Ok(load.await?),
        None => Err(laravel::Error::new(
            500,
            std::io::Error::other("the page data failed to load"),
        )),
    }
}

pub(crate) async fn every_group(cloud: &Cloud) -> laravel::Result<Vec<GroupView>> {
    Ok(groups_of(cloud, Which::All)
        .await?
        .iter()
        .map(views::group)
        .collect())
}

pub(crate) async fn open_teams(cloud: &Cloud) -> laravel::Result<Vec<TeamFolderView>> {
    let folders = cloud.teams.list().await?;
    Ok(folders
        .iter()
        .filter(|folder| folder.deleted_at.is_none())
        .map(views::team_folder)
        .collect())
}

pub(crate) fn kept(name: &str, value: impl Serialize) -> laravel::Result<inertia::Prop> {
    let value = serde_json::to_value(value).map_err(|error| laravel::Error::new(500, error))?;
    let digest = Sha256::digest(value.to_string());
    let stamp = URL_SAFE_NO_PAD.encode(digest.get(..STAMP_BYTES).unwrap_or_default());
    Ok(inertia::Prop::value(value).once_as(format!("{name}:{stamp}")))
}
