use std::collections::HashSet;
use std::io::{self, Write};

use acloud_base::{Error, Result};
use acloud_core::Cloud;
use acloud_core::files::Entry;
use acloud_files::blobs::LocalCopy;

pub const MAX_ENTRIES: usize = 5_000;
pub const MAX_BYTES: i64 = 2 * 1024 * 1024 * 1024;

const LEFT_OUT: &str = "Not included.txt";

pub struct Member {
    pub path: String,
    pub is_dir: bool,
    pub blob: Option<String>,
    pub mtime: i64,
}

#[derive(Default)]
pub struct Plan {
    members: Vec<Member>,
    left_out: Vec<String>,
}

pub async fn plan(cloud: &Cloud, user_id: i64, ids: &[i64]) -> Result<Plan> {
    let mut plan = Plan::default();
    let mut taken = HashSet::new();
    let mut bytes = 0_i64;
    for id in ids {
        let entry = cloud.files.find(user_id, *id).await?;
        let top = unique(&mut taken, &entry.name);
        collect(cloud, user_id, entry, top, &mut plan, &mut bytes).await?;
    }

    if plan.left_out.is_empty() {
        return Ok(plan);
    }
    if !plan.members.iter().any(|member| member.blob.is_some()) {
        return Err(Error::Forbidden);
    }
    plan.left_out.insert(0, unique(&mut taken, LEFT_OUT));

    Ok(plan)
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
    plan: &mut Plan,
    bytes: &mut i64,
) -> Result<()> {
    let mut pending = vec![(root, path)];
    while let Some((entry, path)) = pending.pop() {
        let is_left_out = !entry.node.is_dir && entry.node.blob.is_none();
        *bytes += if is_left_out { 0 } else { entry.node.size };
        let visited = plan.members.len() + plan.left_out.len();
        if visited >= MAX_ENTRIES || *bytes > MAX_BYTES {
            return Err(Error::invalid("ids", "too much to download at once"));
        }
        if is_left_out {
            plan.left_out.push(path);
            continue;
        }
        plan.members.push(Member {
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
    plan: &Plan,
    copy_of: impl Fn(&str) -> Result<LocalCopy>,
) -> Result<()> {
    let mut zip = zip::ZipWriter::new(sink);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .large_file(true);
    for member in &plan.members {
        let corrupt = |error: &dyn std::fmt::Display| Error::invalid("ids", error.to_string());
        if member.is_dir {
            zip.add_directory(format!("{}/", member.path), options)
                .map_err(|error| corrupt(&error))?;
        } else if let Some(blob) = &member.blob {
            zip.start_file(&member.path, options)
                .map_err(|error| corrupt(&error))?;
            let copy = copy_of(blob)?;
            let mut file = std::fs::File::open(&copy).map_err(|error| corrupt(&error))?;
            io::copy(&mut file, &mut zip).map_err(|error| corrupt(&error))?;
        }
    }
    if let Some((name, paths)) = plan.left_out.split_first() {
        zip.start_file(name, options)
            .map_err(|error| Error::invalid("ids", error.to_string()))?;
        writeln!(zip, "You may not read these files:\n{}", paths.join("\n"))
            .map_err(|error| Error::invalid("ids", error.to_string()))?;
    }
    zip.finish()
        .map_err(|error| Error::invalid("ids", error.to_string()))?;

    Ok(())
}
