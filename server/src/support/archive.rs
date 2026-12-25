use std::collections::HashSet;
use std::io::{self, Write};

use acloud_base::{Error, Result};
use acloud_core::Cloud;
use acloud_core::files::Entry;

pub const MAX_ENTRIES: usize = 5_000;
pub const MAX_BYTES: i64 = 2 * 1024 * 1024 * 1024;

pub struct Member {
    pub path: String,
    pub is_dir: bool,
    pub blob: Option<String>,
    pub mtime: i64,
}

pub async fn plan(cloud: &Cloud, user_id: i64, ids: &[i64]) -> Result<Vec<Member>> {
    let mut members = Vec::new();
    let mut taken = HashSet::new();
    let mut bytes = 0_i64;
    for id in ids {
        let entry = cloud.files.find(user_id, *id).await?;
        let top = unique(&mut taken, &entry.name);
        collect(cloud, user_id, entry, top, &mut members, &mut bytes).await?;
    }

    Ok(members)
}

fn unique(taken: &mut HashSet<String>, name: &str) -> String {
    let mut candidate = name.to_owned();
    let mut counter = 1;
    while !taken.insert(candidate.clone()) {
        counter += 1;
        candidate = format!("{name} ({counter})");
    }

    candidate
}

async fn collect(
    cloud: &Cloud,
    user_id: i64,
    root: Entry,
    path: String,
    members: &mut Vec<Member>,
    bytes: &mut i64,
) -> Result<()> {
    let mut pending = vec![(root, path)];
    while let Some((entry, path)) = pending.pop() {
        *bytes += entry.node.size;
        if members.len() >= MAX_ENTRIES || *bytes > MAX_BYTES {
            return Err(Error::invalid("ids", "too much to download at once"));
        }
        members.push(Member {
            path: path.clone(),
            is_dir: entry.node.is_dir,
            blob: entry.node.blob.clone(),
            mtime: entry.node.mtime,
        });
        if entry.node.is_dir {
            for child in cloud.files.children(user_id, entry.node.id).await? {
                let child_path = format!("{path}/{}", child.name);
                pending.push((child, child_path));
            }
        }
    }

    Ok(())
}

pub fn write<W: Write + io::Seek>(
    sink: W,
    members: &[Member],
    open: impl Fn(&str) -> Result<std::fs::File>,
) -> Result<()> {
    let mut zip = zip::ZipWriter::new(sink);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .large_file(true);
    for member in members {
        let corrupt = |error: &dyn std::fmt::Display| Error::invalid("ids", error.to_string());
        if member.is_dir {
            zip.add_directory(format!("{}/", member.path), options)
                .map_err(|error| corrupt(&error))?;
        } else if let Some(blob) = &member.blob {
            zip.start_file(&member.path, options)
                .map_err(|error| corrupt(&error))?;
            let mut file = open(blob)?;
            io::copy(&mut file, &mut zip).map_err(|error| corrupt(&error))?;
        }
    }
    zip.finish()
        .map_err(|error| Error::invalid("ids", error.to_string()))?;

    Ok(())
}
