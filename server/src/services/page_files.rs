use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use acloud_core::page_files::PageFiles;

const FOLDER: &str = "build/assets";
const PACKED: &str = ".gz";
const PACKED_BETTER: &str = ".br";

fn folder() -> PathBuf {
    laravel::config().app.public_path(FOLDER)
}

async fn names(folder: &Path) -> std::io::Result<BTreeSet<String>> {
    let mut entries = match tokio::fs::read_dir(folder).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(error) => return Err(error),
    };
    let mut names = BTreeSet::new();
    while let Some(entry) = entries.next_entry().await? {
        if let Ok(name) = entry.file_name().into_string() {
            names.insert(name);
        }
    }
    Ok(names)
}

fn one_form_of_each(names: &BTreeSet<String>) -> Vec<String> {
    names
        .iter()
        .filter(|name| {
            !name.ends_with(PACKED_BETTER) && !names.contains(&format!("{name}{PACKED}"))
        })
        .cloned()
        .collect()
}

pub async fn share(files: &PageFiles, folder: &Path) -> laravel::Result<()> {
    let own = one_form_of_each(&names(folder).await?);
    for name in files.missing(own).await? {
        let content = tokio::fs::read(folder.join(&name)).await?;
        files.keep(&name, &content).await?;
    }
    Ok(())
}

pub async fn share_or_warn(files: &PageFiles) {
    if let Err(error) = share(files, &folder()).await {
        tracing::warn!(%error, "servers of another version cannot answer for the page files of this one");
    }
}
