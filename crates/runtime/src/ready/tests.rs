use std::{
    fs,
    io::{Read, Seek},
    path::PathBuf,
    process::Command,
};

use super::{
    sealed::{self, Refusal, Subject},
    *,
};
use crate::{engine, limits::Limits};

const KEY: [u8; OUT_LEN] = [7; OUT_LEN];
const CODE: &[u8] = b"finished machine code";

fn subject(engine: &str, package: &str) -> Subject {
    Subject {
        engine: blake3::hash(engine.as_bytes()),
        package: blake3::hash(package.as_bytes()),
    }
}

struct Saved {
    folder: tempfile::TempDir,
    subject: Subject,
}

impl Saved {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let subject = subject("engine", "package");
        sealed::save(folder.path(), &KEY, &subject, CODE).unwrap();
        Self { folder, subject }
    }

    fn path(&self) -> PathBuf {
        self.folder.path().join(self.subject.file_name(&KEY))
    }

    fn change(&self, change: impl FnOnce(&mut Vec<u8>)) {
        let mut bytes = fs::read(self.path()).unwrap();
        change(&mut bytes);
        fs::write(self.path(), bytes).unwrap();
    }

    fn open(&self) -> Result<Vec<u8>, Refusal> {
        self.open_as(&KEY, &self.subject)
    }

    fn open_as(&self, key: &[u8; OUT_LEN], subject: &Subject) -> Result<Vec<u8>, Refusal> {
        sealed::open(self.folder.path(), key, subject).map(|code| content(&code))
    }
}

fn content(code: &sealed::Checked) -> Vec<u8> {
    let mut file = code.file();
    let mut found = Vec::new();
    file.rewind().unwrap();
    file.read_to_end(&mut found).unwrap();
    found
}

fn is_damaged(outcome: &Result<Vec<u8>, Refusal>) -> bool {
    matches!(outcome, Err(Refusal::Damaged))
}

#[test]
fn saved_code_is_opened_again_and_only_the_server_can_read_it() {
    let saved = Saved::new();

    assert_eq!(saved.open().unwrap(), CODE);
    let mode = fs::metadata(saved.path()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn one_changed_bit_anywhere_in_the_file_is_refused() {
    let length = fs::metadata(Saved::new().path()).unwrap().len() as usize;
    for at in 0..length {
        let saved = Saved::new();
        saved.change(|bytes| bytes[at] ^= 1);
        assert!(is_damaged(&saved.open()), "byte {at}");
    }
}

#[test]
fn a_file_that_is_cut_off_or_longer_is_refused() {
    let length = fs::metadata(Saved::new().path()).unwrap().len() as usize;
    for left in 0..length {
        let saved = Saved::new();
        saved.change(|bytes| bytes.truncate(left));
        assert!(is_damaged(&saved.open()), "{left} bytes left");
    }
    let saved = Saved::new();
    saved.change(|bytes| bytes.push(0));
    assert!(is_damaged(&saved.open()));
}

#[test]
fn a_file_of_another_package_or_engine_is_refused_under_a_wrong_name() {
    for other in [subject("engine", "other"), subject("other", "package")] {
        let saved = Saved::new();
        fs::rename(
            saved.path(),
            saved.folder.path().join(other.file_name(&KEY)),
        )
        .unwrap();

        assert!(is_damaged(&saved.open_as(&KEY, &other)));
        assert!(matches!(saved.open(), Err(Refusal::Missing)));
    }
}

#[test]
fn a_file_made_with_another_key_is_refused() {
    let (saved, other) = (Saved::new(), [8; OUT_LEN]);
    let other_name = saved.subject.file_name(&other);
    assert_ne!(other_name, saved.subject.file_name(&KEY));
    fs::rename(saved.path(), saved.folder.path().join(other_name)).unwrap();

    assert!(is_damaged(&saved.open_as(&other, &saved.subject)));
}

#[test]
fn a_link_or_a_folder_in_place_of_the_file_is_refused() {
    let saved = Saved::new();
    let elsewhere = saved.folder.path().join("elsewhere");
    fs::rename(saved.path(), &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, saved.path()).unwrap();
    assert!(is_damaged(&saved.open()));

    fs::remove_file(saved.path()).unwrap();
    fs::create_dir(saved.path()).unwrap();
    assert!(is_damaged(&saved.open()));
}

#[test]
fn a_named_pipe_in_place_of_the_file_is_refused_without_waiting() {
    let saved = Saved::new();
    fs::remove_file(saved.path()).unwrap();
    let made = Command::new("mkfifo").arg(saved.path()).status().unwrap();
    assert!(made.success());

    assert!(is_damaged(&saved.open()));
    tidy::touch(&saved.path()).unwrap();
}

#[test]
fn checked_code_cannot_be_swapped_afterwards() {
    let saved = Saved::new();
    let checked = sealed::open(saved.folder.path(), &KEY, &saved.subject).unwrap();

    saved.change(|bytes| bytes.fill(0));
    fs::remove_file(saved.path()).unwrap();
    fs::write(saved.path(), b"other code").unwrap();

    assert_eq!(content(&checked), CODE);
    assert_eq!(fs::read_dir(saved.folder.path()).unwrap().count(), 1);
}

#[test]
fn the_key_is_for_this_purpose_alone() {
    let apps = |secret: &str| ReadyApps::new(PathBuf::new(), secret, PathBuf::new());

    assert_eq!(apps("one").key, apps("one").key);
    assert_ne!(apps("one").key, apps("two").key);
    assert_ne!(&apps("one").key, blake3::hash(b"one").as_bytes());
}

#[test]
fn the_compiler_and_the_server_have_the_same_engine_and_other_settings_another() {
    let small = Limits::within(Some(512 << 20));
    let server = engine::engine(&small, Arc::default()).unwrap();
    let compiler = engine::compiler(&Limits::default()).unwrap();
    let other = Engine::new(wasmtime::Config::new().consume_fuel(false)).unwrap();

    assert_eq!(identity(server.inner()), identity(&compiler));
    assert_ne!(identity(&other), identity(&compiler));
}

#[test]
fn the_folder_is_closed_to_others_and_a_link_is_not_used() {
    let around = tempfile::tempdir().unwrap();
    let folder = around.path().join("apps");
    fs::create_dir(&folder).unwrap();
    fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();
    let apps = |folder: PathBuf| ReadyApps::new(folder, "secret", PathBuf::new());

    apps(folder.clone()).prepare_folder().unwrap();
    let mode = fs::metadata(&folder).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);

    let link = around.path().join("link");
    std::os::unix::fs::symlink(&folder, &link).unwrap();
    assert!(apps(link).prepare_folder().is_err());
}

#[test]
#[cfg(target_os = "linux")]
fn a_folder_that_forbids_running_code_is_not_used() {
    let memory = Path::new("/dev/shm");
    let folder = tempfile::tempdir_in(memory).unwrap();
    let apps = ReadyApps::new(folder.path().to_owned(), "secret", PathBuf::new());

    assert!(tidy::forbids_code(Path::new("/proc")).unwrap());
    assert!(!tidy::forbids_code(&std::env::temp_dir()).unwrap());
    let problem = apps.prepare_folder().err().map(|error| error.to_string());
    assert_eq!(
        problem.is_some_and(|problem| problem.contains("noexec")),
        tidy::forbids_code(memory).unwrap()
    );
}
