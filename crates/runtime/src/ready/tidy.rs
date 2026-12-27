use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use super::sealed::{UNFINISHED, open_stored};

const UNUSED_AFTER: Duration = Duration::from_hours(30 * 24);
const UNFINISHED_AFTER: Duration = Duration::from_hours(1);
const MAX_BYTES: u64 = 1024 * 1024 * 1024;
const SHARE_OF_FILE_SYSTEM: u64 = 4;

#[derive(Default)]
pub(super) struct Copies {
    pub(super) count: u64,
    pub(super) bytes: u64,
}

pub(super) type InUse = HashMap<String, Copies>;

struct Stored {
    path: PathBuf,
    name: String,
    used_at: SystemTime,
    bytes: u64,
}

impl Stored {
    fn is_older_than(&self, age: Duration) -> bool {
        self.used_at.elapsed().is_ok_and(|passed| passed > age)
    }

    fn bytes_with_copy(&self) -> u64 {
        self.bytes.saturating_mul(2)
    }
}

pub(super) fn budget(folder: &Path) -> io::Result<u64> {
    let found = rustix::fs::statvfs(folder)?;
    Ok(share_of(found.f_blocks.saturating_mul(found.f_frsize)))
}

fn share_of(file_system_bytes: u64) -> u64 {
    (file_system_bytes / SHARE_OF_FILE_SYSTEM).min(MAX_BYTES)
}

#[cfg(target_os = "linux")]
pub(super) fn forbids_code(folder: &Path) -> io::Result<bool> {
    use rustix::fs::{StatVfsMountFlags, statvfs};
    Ok(statvfs(folder)?.f_flag.contains(StatVfsMountFlags::NOEXEC))
}

#[cfg(not(target_os = "linux"))]
pub(super) fn forbids_code(_: &Path) -> io::Result<bool> {
    Ok(false)
}

pub(super) fn touch(path: &Path) -> io::Result<()> {
    open_stored(path)?.set_modified(SystemTime::now())
}

pub(super) fn make_room(
    folder: &Path,
    in_use: &InUse,
    new_bytes: u64,
    budget: u64,
) -> io::Result<bool> {
    let copies = in_use.values().map(|copies| copies.count * copies.bytes);
    let mut needed = new_bytes.saturating_mul(2) + copies.sum::<u64>();
    let mut unused = Vec::new();
    for file in stored(folder)? {
        if file.name.starts_with(UNFINISHED) && file.is_older_than(UNFINISHED_AFTER) {
            remove(&file.path)?;
        } else if file.name.starts_with(UNFINISHED) || in_use.contains_key(&file.name) {
            needed += file.bytes;
        } else {
            unused.push(file);
        }
    }
    if needed > budget {
        return Ok(false);
    }
    unused.sort_by_key(|file| std::cmp::Reverse(file.used_at));
    for file in unused {
        needed = needed.saturating_add(file.bytes_with_copy());
        if needed > budget {
            remove(&file.path)?;
        }
    }
    Ok(true)
}

pub(super) fn remove_long_unused(folder: &Path, in_use: &InUse) -> io::Result<()> {
    stored(folder)?
        .iter()
        .filter(|file| !in_use.contains_key(&file.name) && file.is_older_than(UNUSED_AFTER))
        .try_for_each(|file| remove(&file.path))
}

pub(super) fn remove(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn stored(folder: &Path) -> io::Result<Vec<Stored>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let Ok(found) = entry.metadata() else {
            continue;
        };
        if found.is_file() {
            files.push(Stored {
                path: entry.path(),
                name: entry.file_name().to_string_lossy().into_owned(),
                used_at: found.modified()?,
                bytes: found.len(),
            });
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use super::*;

    const FILE_BYTES: u64 = 100;

    fn file(folder: &Path, name: &str, days_old: u64) {
        let path = folder.join(name);
        std::fs::write(&path, [0; FILE_BYTES as usize]).unwrap();
        let then = SystemTime::now() - Duration::from_hours(days_old * 24);
        File::open(&path).unwrap().set_modified(then).unwrap();
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = stored(folder)
            .unwrap()
            .into_iter()
            .map(|file| file.name)
            .collect();
        names.sort();
        names
    }

    fn used(name: &str) -> InUse {
        let copies = Copies {
            count: 1,
            bytes: FILE_BYTES,
        };
        HashMap::from([(name.to_owned(), copies)])
    }

    #[test]
    fn long_unused_files_go_and_files_in_use_stay() {
        let folder = tempfile::tempdir().unwrap();
        file(folder.path(), "used", 90);
        file(folder.path(), "unused", 31);
        file(folder.path(), "recent", 29);

        remove_long_unused(folder.path(), &used("used")).unwrap();

        assert_eq!(names(folder.path()), ["recent", "used"]);
    }

    #[test]
    fn room_is_made_by_the_files_unused_for_longest_and_counts_every_copy() {
        let folder = tempfile::tempdir().unwrap();
        for (name, days) in [("used", 9), ("old", 8), ("older", 9), ("new", 1)] {
            file(folder.path(), name, days);
        }

        let has_room = make_room(folder.path(), &used("used"), FILE_BYTES, 6 * FILE_BYTES);

        assert!(has_room.unwrap());
        assert_eq!(names(folder.path()), ["new", "used"]);
    }

    #[test]
    fn a_file_that_can_never_fit_drives_nothing_out() {
        let folder = tempfile::tempdir().unwrap();
        file(folder.path(), "used", 1);
        file(folder.path(), "other", 1);

        let has_room = make_room(folder.path(), &used("used"), FILE_BYTES, 4 * FILE_BYTES - 1);

        assert!(!has_room.unwrap());
        assert_eq!(names(folder.path()), ["other", "used"]);
    }

    #[test]
    fn unfinished_files_of_a_crash_go_and_one_being_written_stays() {
        let folder = tempfile::tempdir().unwrap();
        file(folder.path(), ".new-crashed", 1);
        file(folder.path(), ".new-being-written", 0);

        assert!(make_room(folder.path(), &InUse::new(), 1, MAX_BYTES).unwrap());

        assert_eq!(names(folder.path()), [".new-being-written"]);
    }

    #[test]
    fn the_budget_is_a_quarter_of_the_file_system_and_at_most_one_gibibyte() {
        const MEBIBYTE: u64 = 1024 * 1024;
        let folder = tempfile::tempdir().unwrap();

        assert_eq!(share_of(128 * MEBIBYTE), 32 * MEBIBYTE);
        assert_eq!(share_of(1024 * 1024 * MEBIBYTE), 1024 * MEBIBYTE);
        assert!((1..=MAX_BYTES).contains(&budget(folder.path()).unwrap()));
    }
}
