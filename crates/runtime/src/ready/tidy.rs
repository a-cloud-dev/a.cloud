use std::{
    collections::HashSet,
    fs::{DirEntry, File},
    io,
    path::Path,
    time::{Duration, SystemTime},
};

use super::sealed::UNFINISHED;

const UNUSED_AFTER: Duration = Duration::from_hours(30 * 24);
const UNFINISHED_AFTER: Duration = Duration::from_hours(1);
const MAX_FOLDER_BYTES: u64 = 1024 * 1024 * 1024;

struct Kept {
    entry: DirEntry,
    used_at: SystemTime,
    bytes: u64,
}

pub(super) fn touch(path: &Path) -> io::Result<()> {
    File::open(path)?.set_modified(SystemTime::now())
}

pub(super) fn tidy(folder: &Path, in_use: &HashSet<String>) -> io::Result<()> {
    tidy_to(folder, in_use, MAX_FOLDER_BYTES)
}

fn tidy_to(folder: &Path, in_use: &HashSet<String>, max_bytes: u64) -> io::Result<()> {
    let now = SystemTime::now();
    let mut kept = Vec::new();
    let mut bytes = 0;
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let Ok(found) = entry.metadata() else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if !found.is_file() {
            continue;
        }
        if in_use.contains(&name) {
            bytes += found.len();
            let _ = touch(&entry.path());
            continue;
        }
        let used_at = found.modified()?;
        let limit = if name.starts_with(UNFINISHED) {
            UNFINISHED_AFTER
        } else {
            UNUSED_AFTER
        };
        if now.duration_since(used_at).is_ok_and(|age| age > limit) {
            remove(&entry.path())?;
            continue;
        }
        bytes += found.len();
        kept.push(Kept {
            entry,
            used_at,
            bytes: found.len(),
        });
    }
    kept.sort_by_key(|file| file.used_at);
    for file in kept {
        if bytes <= max_bytes {
            break;
        }
        remove(&file.entry.path())?;
        bytes -= file.bytes;
    }
    Ok(())
}

pub(super) fn remove(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(folder: &Path, name: &str, days_old: u64) {
        let path = folder.join(name);
        std::fs::write(&path, [0; 100]).unwrap();
        let then = SystemTime::now() - Duration::from_hours(days_old * 24);
        File::open(&path).unwrap().set_modified(then).unwrap();
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn unused_and_unfinished_files_go_and_files_in_use_stay() {
        let folder = tempfile::tempdir().unwrap();
        file(folder.path(), "used", 90);
        file(folder.path(), "unused", 31);
        file(folder.path(), "recent", 29);
        file(folder.path(), ".new-crashed", 1);
        file(folder.path(), ".new-being-written", 0);

        tidy(folder.path(), &HashSet::from(["used".to_owned()])).unwrap();

        assert_eq!(
            names(folder.path()),
            [".new-being-written", "recent", "used"]
        );
    }

    #[test]
    fn a_folder_that_is_too_big_loses_the_files_unused_for_longest() {
        let folder = tempfile::tempdir().unwrap();
        for (name, days) in [("used", 9), ("old", 8), ("older", 9), ("new", 1)] {
            file(folder.path(), name, days);
        }

        tidy_to(folder.path(), &HashSet::from(["used".to_owned()]), 200).unwrap();

        assert_eq!(names(folder.path()), ["new", "used"]);
    }
}
