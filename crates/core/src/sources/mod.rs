mod apps;
mod extract;
mod files;
mod people;
mod trail;
mod zones;

use std::sync::Arc;

use acloud_base::Db;
use acloud_files::blobs::Blobs;
use acloud_search::{Search, Sources};

pub use extract::{Extractor, Extractors};

pub(crate) fn search(base: &Db, blobs: Blobs, extractors: Extractors) -> Search {
    let files = files::FileSource::new(base.clone(), blobs, extractors);
    let sources = Sources::new(vec![
        Arc::new(files),
        Arc::new(people::PeopleSource),
        Arc::new(apps::AppSource),
    ]);
    Search::new(base.clone(), sources, Arc::new(trail::AuditTrail))
}
