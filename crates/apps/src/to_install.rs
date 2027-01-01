use acloud_store::Migration;
use bytes::Bytes;
use serde_json::Value;

use crate::authors::Author;
use crate::files::PackageFile;
use crate::model::PluginArtwork;
use crate::pages::ComponentPage;
use crate::resolve::{ComponentEdge, ComponentImport};
use crate::subscriptions::ComponentSubscription;

pub struct Install {
    pub plugin: String,
    pub version: String,
    pub is_in_development: bool,
    pub digest: String,
    pub authority: String,
    pub author: Option<Author>,
    pub manifest: Value,
    pub imports: Vec<ComponentImport>,
    pub exports: Vec<String>,
    pub source: Option<String>,
    pub permissions: Vec<(String, Option<String>)>,
    pub connections: Vec<ComponentEdge>,
    pub subscriptions: Option<Vec<ComponentSubscription>>,
    pub revision: i64,
    pub migrations: Vec<Migration>,
    pub artwork: Option<Vec<(PluginArtwork, Bytes)>>,
    pub page: Option<ComponentPage>,
    pub page_files: Vec<Bytes>,
    pub package_files: Vec<(PackageFile, Bytes)>,
    pub code: Code,
}

pub enum Code {
    Stored(String),
    New(Bytes),
}
