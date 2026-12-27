use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::{Duration, SystemTime},
};

use acloud_runtime::*;

use crate::{
    budgets::Instant,
    fixtures,
    world::{TestAudit, TestAuthorizer, World, call},
};

pub const COMPILER: &str = env!("CARGO_BIN_EXE_acloud-compile");
const NO_COMPILER: &str = "/nonexistent/acloud-compile";
const FULL_DISK: &str = "ACLOUD_TEST_FULL_DISK";

struct Started {
    world: Arc<World>,
    answer: u32,
    compiled_in_server: u64,
}

impl Started {
    fn problem(&self) -> Option<String> {
        self.world.runtime.compiler_problem()
    }
}

async fn start(folder: &Path, secret: &str, compiler: &str) -> Started {
    start_apps(1, folder, secret, compiler).await
}

async fn world(folder: &Path, secret: &str, compiler: &str) -> Arc<World> {
    world_with(ReadyApps::new(folder.to_owned(), secret, compiler.into())).await
}

pub async fn world_with(ready: ReadyApps) -> Arc<World> {
    let authorizer = Arc::new(TestAuthorizer::default());
    let audit = Arc::new(TestAudit::default());
    let runtime = Runtime::start_with_ready_apps(
        Limits::default(),
        authorizer.clone(),
        audit.clone(),
        Arc::new(Instant(Vec::new())),
        ready,
    )
    .await
    .unwrap();
    Arc::new(World {
        runtime,
        authorizer,
        audit,
    })
}

async fn start_apps(count: usize, folder: &Path, secret: &str, compiler: &str) -> Started {
    let world = world(folder, secret, compiler).await;
    let (app, second) = (fixtures::plus("front", 2), fixtures::plus("back", 3));
    let apps: [(&str, &[u8]); 2] = [("a", &app), ("b", &second)];
    world.prepare("g", &apps[..count], &[]).await.unwrap();
    let answer = world.number(call("g", "a", "front", 40)).await.unwrap();
    let compiled_in_server = world.runtime.stats().compiled_in_server;
    Started {
        world,
        answer,
        compiled_in_server,
    }
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    found.sort();
    found
}

pub fn program(folder: &Path, script: &str) -> String {
    let path = folder.join("compiler");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path.to_str().unwrap().to_owned()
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
    assert_eq!(
        (first.compiled_in_server, second.compiled_in_server),
        (0, 0)
    );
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
async fn servers_with_different_keys_on_one_folder_keep_their_own_files() {
    let folder = tempfile::tempdir().unwrap();

    for secret in ["secret", "another"] {
        let first = start(folder.path(), secret, COMPILER).await;
        assert_eq!((first.answer, first.problem()), (42, None));
    }

    assert_eq!(files(folder.path()).len(), 2);
    for secret in ["secret", "another"] {
        let next = start(folder.path(), secret, NO_COMPILER).await;
        assert_eq!((next.problem(), next.compiled_in_server), (None, 0));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn code_the_engine_refuses_is_thrown_away_and_other_apps_are_still_stored() {
    let around = tempfile::tempdir().unwrap();
    let folder = around.path().join("apps");
    let once = around.path().join("once");
    let script = format!(
        "#!/bin/sh\nif mkdir {} 2>/dev/null; then {COMPILER} | head -c 4096; else exec {COMPILER}; fi\n",
        once.display()
    );
    let compiler = program(around.path(), &script);

    let first = start_apps(2, &folder, "secret", &compiler).await;

    assert_eq!((first.answer, first.compiled_in_server), (42, 1));
    assert!(first.problem().unwrap().contains("the engine refuses it"));
    only(&folder);
    let second = start_apps(2, &folder, "secret", &compiler).await;
    assert_eq!((second.problem(), second.compiled_in_server), (None, 0));
    assert_eq!(files(&folder).len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_cannot_be_opened_is_made_anew_and_switches_nothing_off() {
    let folder = tempfile::tempdir().unwrap();
    start(folder.path(), "secret", COMPILER).await;
    let file = only(folder.path());
    let without_permission = |file: &Path| {
        fs::set_permissions(file, fs::Permissions::from_mode(0o000)).unwrap();
    };
    let link_to_itself = |file: &Path| {
        fs::remove_file(file).unwrap();
        std::os::unix::fs::symlink(file, file).unwrap();
    };

    for spoil in [&without_permission as &dyn Fn(&Path), &link_to_itself] {
        spoil(&file);
        let started = start_apps(2, folder.path(), "secret", COMPILER).await;

        assert_eq!((started.answer, started.problem()), (42, None));
        assert_eq!(started.compiled_in_server, 0);
        assert_eq!(files(folder.path()).len(), 2);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_an_app_clears_away_what_a_crash_left_behind() {
    let folder = tempfile::tempdir().unwrap();
    let left_behind = folder.path().join(".new-crashed");
    let long_ago = SystemTime::now() - Duration::from_hours(2);
    let file = fs::File::create(&left_behind).unwrap();
    file.set_modified(long_ago).unwrap();

    let started = start(folder.path(), "secret", COMPILER).await;

    assert_eq!((started.answer, started.problem()), (42, None));
    assert_ne!(only(folder.path()), left_behind);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_cannot_be_deleted_leaves_only_its_app_to_the_server() {
    let folder = tempfile::tempdir().unwrap();
    start(folder.path(), "secret", COMPILER).await;
    let file = only(folder.path());
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();

    let started = start_apps(2, folder.path(), "secret", COMPILER).await;

    assert_eq!((started.answer, started.compiled_in_server), (42, 1));
    assert!(started.problem().is_some());
    assert_eq!(files(folder.path()).len(), 2);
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
async fn an_app_that_ends_the_compiler_is_tried_once_per_installation_and_never_in_the_server() {
    let around = tempfile::tempdir().unwrap();
    let file = around.path().join("file");
    fs::write(&file, "").unwrap();
    let runs = around.path().join("runs");
    let app = fixtures::plus("front", 2);

    for folder in [around.path().join("apps"), file.join("apps")] {
        for end in [
            "kill -XCPU $$",
            "kill -ABRT $$",
            "exit 101",
            "echo invalid: too many locals >&2; exit 2",
        ] {
            fs::write(&runs, "").unwrap();
            let script = format!(
                "#!/bin/sh\ncat > /dev/null\necho run >> {}\n{end}\n",
                runs.display()
            );
            let world = world(&folder, "secret", &program(around.path(), &script)).await;

            for generation in ["g", "h"] {
                let refused = world.prepare(generation, &[("a", &app)], &[]).await;
                let is_refused = matches!(refused, Err(Error::Incompatible(_)));
                assert!(is_refused, "{end}: {:?}", refused.err());
            }

            assert_eq!(world.runtime.stats().compiled_in_server, 0, "{end}");
            assert_eq!(fs::read_to_string(&runs).unwrap(), "run\nrun\n", "{end}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_code_of_a_compiler_from_another_version_is_not_stored() {
    let around = tempfile::tempdir().unwrap();
    let folder = around.path().join("apps");
    let script = "#!/bin/sh\ncat > /dev/null\nhead -c 64 /dev/zero\n";
    let compiler = program(around.path(), script);

    let started = start(&folder, "secret", &compiler).await;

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

    let printed = String::from_utf8_lossy(&full.stdout);
    assert!(full.status.success(), "{full:?}");
    assert!(printed.contains("1 passed"), "{printed}");
    assert_eq!(files(folder.path()), Vec::<PathBuf>::new());
}
