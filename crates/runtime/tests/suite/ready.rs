use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

use acloud_runtime::*;

use crate::{
    budgets::Instant,
    fixtures,
    world::{TestAudit, TestAuthorizer, World, call},
};

const COMPILER: &str = env!("CARGO_BIN_EXE_acloud-compile");
const NO_COMPILER: &str = "/nonexistent/acloud-compile";
const FULL_DISK: &str = "ACLOUD_TEST_FULL_DISK";

struct Started {
    world: Arc<World>,
    answer: u32,
}

impl Started {
    fn problem(&self) -> Option<String> {
        self.world.runtime.compiler_problem()
    }
}

async fn start(folder: &Path, secret: &str, compiler: &str) -> Started {
    let authorizer = Arc::new(TestAuthorizer::default());
    let audit = Arc::new(TestAudit::default());
    let ready = ReadyApps::new(folder.to_owned(), secret, compiler.into());
    let runtime = Runtime::start_with_ready_apps(
        Limits::default(),
        authorizer.clone(),
        audit.clone(),
        Arc::new(Instant(Vec::new())),
        ready,
    )
    .await
    .unwrap();
    let world = Arc::new(World {
        runtime,
        authorizer,
        audit,
    });
    let app = fixtures::plus("front", 2);
    world.prepare("g", &[("a", &app)], &[]).await.unwrap();
    let answer = world.number(call("g", "a", "front", 40)).await.unwrap();
    Started { world, answer }
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    found.sort();
    found
}

fn only(folder: &Path) -> PathBuf {
    let [file] = <[PathBuf; 1]>::try_from(files(folder)).unwrap();
    file
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_is_compiled_once_and_ready_at_the_next_start() {
    let folder = tempfile::tempdir().unwrap();

    let first = start(folder.path(), "secret", COMPILER).await;
    let file = only(folder.path());
    let second = start(folder.path(), "secret", NO_COMPILER).await;

    assert_eq!((first.answer, first.problem()), (42, None));
    assert_eq!((second.answer, second.problem()), (42, None));
    let mode = fs::metadata(file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_changed_file_and_a_cut_off_file_are_thrown_away_and_made_anew() {
    let folder = tempfile::tempdir().unwrap();
    start(folder.path(), "secret", COMPILER).await;
    let file = only(folder.path());
    let good = fs::read(&file).unwrap();
    let mut changed = good.clone();
    let middle = changed.len() / 2;
    changed[middle] ^= 1;
    let cut_off = good[..good.len() / 2].to_vec();

    for bad in [changed, cut_off, Vec::new()] {
        fs::write(&file, &bad).unwrap();
        let started = start(folder.path(), "secret", COMPILER).await;

        assert_eq!((started.answer, started.problem()), (42, None));
        assert_ne!(fs::read(only(folder.path())).unwrap(), bad);
        let next = start(folder.path(), "secret", NO_COMPILER).await;
        assert_eq!((next.answer, next.problem()), (42, None));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_changed_key_makes_every_file_anew() {
    let folder = tempfile::tempdir().unwrap();
    start(folder.path(), "secret", COMPILER).await;
    let before = fs::read(only(folder.path())).unwrap();

    let started = start(folder.path(), "another", COMPILER).await;

    assert_eq!((started.answer, started.problem()), (42, None));
    assert_ne!(fs::read(only(folder.path())).unwrap(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_usable_folder_or_compiler_apps_run_and_the_reason_is_known() {
    let around = tempfile::tempdir().unwrap();
    let file = around.path().join("file");
    fs::write(&file, "").unwrap();

    let no_folder = start(&file.join("apps"), "secret", COMPILER).await;
    let no_compiler = start(&around.path().join("apps"), "secret", NO_COMPILER).await;

    for (started, reason) in [
        (no_folder, "Not a directory"),
        (no_compiler, "could not run"),
    ] {
        let problem = started.problem().unwrap();
        assert_eq!(started.answer, 42);
        assert!(problem.contains(reason), "{problem}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_code_of_a_compiler_from_another_version_is_not_stored() {
    let around = tempfile::tempdir().unwrap();
    let folder = around.path().join("apps");
    let compiler = around.path().join("compiler");
    fs::write(
        &compiler,
        "#!/bin/sh\ncat > /dev/null\nhead -c 64 /dev/zero\n",
    )
    .unwrap();
    fs::set_permissions(&compiler, fs::Permissions::from_mode(0o700)).unwrap();

    let started = start(&folder, "secret", compiler.to_str().unwrap()).await;

    assert_eq!(started.answer, 42);
    assert!(started.problem().unwrap().contains("another version"));
    assert_eq!(files(&folder), Vec::<PathBuf>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn servers_that_start_at_once_on_one_folder_do_not_disturb_each_other() {
    let folder = tempfile::tempdir().unwrap();

    let started = tokio::join!(
        start(folder.path(), "secret", COMPILER),
        start(folder.path(), "secret", COMPILER),
        start(folder.path(), "secret", COMPILER),
    );

    for started in [started.0, started.1, started.2] {
        assert_eq!((started.answer, started.problem()), (42, None));
    }
    only(folder.path());
}

#[tokio::test(flavor = "multi_thread")]
async fn on_a_full_disk_the_app_runs_and_nothing_half_written_stays() {
    if let Some(folder) = std::env::var_os(FULL_DISK) {
        let started = start(Path::new(&folder), "secret", COMPILER).await;
        let problem = started.problem().unwrap();
        assert_eq!(started.answer, 42);
        assert!(problem.contains("File too large"), "{problem}");
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let itself = "ready::on_a_full_disk_the_app_runs_and_nothing_half_written_stays";

    let full = Command::new("sh")
        .args([
            "-c",
            "trap '' XFSZ; ulimit -f 1; exec \"$0\" \"$1\" --exact",
        ])
        .arg(std::env::current_exe().unwrap())
        .arg(itself)
        .env(FULL_DISK, folder.path())
        .output()
        .unwrap();

    assert!(full.status.success(), "{full:?}");
    assert_eq!(files(folder.path()), Vec::<PathBuf>::new());
}
