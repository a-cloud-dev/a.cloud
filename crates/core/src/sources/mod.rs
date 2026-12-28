pub mod apps;
mod files;
pub mod newest;
mod people;
mod words;
mod zones;

use std::sync::Arc;

use acloud_base::Db;
use acloud_files::blobs::Blobs;
use acloud_search::{Search, Sources};

pub use words::{Reader, Readers};

pub(crate) fn search(base: &Db, blobs: Blobs, readers: Readers) -> Search {
    let files = files::FileSource::new(base.clone(), blobs, readers);
    let sources = Sources::new(vec![
        Arc::new(files),
        Arc::new(people::PeopleSource),
        Arc::new(apps::AppSource),
    ]);
    Search::new(base.clone(), sources)
}
