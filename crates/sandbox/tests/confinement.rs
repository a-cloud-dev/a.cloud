#![cfg(target_os = "linux")]
#![expect(clippy::expect_used)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::os::unix::net::UnixStream;

use acloud_sandbox::{ALLOW_UNCONFINED, Confinement, Limits, confine, enter};

const CHILD_MARKER: &str = "ACLOUD_CONFINED_CHILD";
const UNSUPPORTED_EXIT: i32 = 3;
const OPENED_EXIT: i32 = 4;
const CONNECTED_EXIT: i32 = 5;
const NETWORK_ABI: (u32, u32) = (6, 7);

#[test]
fn a_confined_process_cannot_open_any_file_or_connect() {
    if std::env::var_os(CHILD_MARKER).is_some() {
        confined_child();
    }
    let status = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "a_confined_process_cannot_open_any_file_or_connect",
            "--nocapture",
        ])
        .env(CHILD_MARKER, "1")
        .status()
        .expect("child");

    match status.code() {
        Some(0) => {}
        Some(UNSUPPORTED_EXIT) => not_run(),
        other => panic!("the confined child ended with {other:?}"),
    }
}

fn not_run() {
    assert!(
        std::env::var_os("CI").is_none(),
        "this kernel has no Landlock, and in CI that proof must run"
    );
    writeln!(std::io::stderr(), "\nNOT RUN: this kernel has no Landlock")
        .expect("a place to say so");
}

fn kernel_release() -> (u32, u32) {
    let release = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let mut parts = release
        .split(['.', '-'])
        .map(|p| p.parse::<u32>().unwrap_or(0));

    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

fn confined_child() -> ! {
    let before = std::fs::File::open("/etc/hostname").is_ok()
        || std::fs::File::open("/proc/self/status").is_ok();
    assert!(
        before,
        "the child must be able to open a file before it is confined"
    );
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    if let Confinement::Unavailable(_) = confine(&[]) {
        std::process::exit(UNSUPPORTED_EXIT);
    }
    let opened = ["/etc/hostname", "/proc/self/status", "/tmp", "/"]
        .iter()
        .any(|path| std::fs::File::open(path).is_ok());
    if opened {
        std::process::exit(OPENED_EXIT);
    }
    if kernel_release() >= NETWORK_ABI && TcpStream::connect(address).is_ok() {
        std::process::exit(CONNECTED_EXIT);
    }
    std::process::exit(0);
}

const SCRATCH_MARKER: &str = "ACLOUD_SCRATCH_CHILD";

#[test]
fn a_scratch_folder_stays_writable_and_nothing_else_does() {
    if let Some(folder) = std::env::var_os(SCRATCH_MARKER) {
        scratch_child(std::path::Path::new(&folder));
    }
    let folder = std::env::temp_dir().join(format!("acloud-scratch-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let status = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "a_scratch_folder_stays_writable_and_nothing_else_does",
            "--nocapture",
        ])
        .env(SCRATCH_MARKER, &folder)
        .status()
        .expect("child");
    let _ = std::fs::remove_dir_all(&folder);
    match status.code() {
        Some(0) => {}
        Some(UNSUPPORTED_EXIT) => not_run(),
        other => panic!("the confined child ended with {other:?}"),
    }
}

fn scratch_child(folder: &std::path::Path) -> ! {
    if let Confinement::Unavailable(_) = confine(&[folder]) {
        std::process::exit(UNSUPPORTED_EXIT);
    }
    let inside = std::fs::write(folder.join("a.txt"), b"x").is_ok()
        && std::fs::read(folder.join("a.txt")).is_ok();
    let outside = std::fs::write(folder.with_extension("other"), b"x").is_ok()
        || std::fs::File::open("/etc/hostname").is_ok();
    std::process::exit(if inside && !outside { 0 } else { OPENED_EXIT });
}

const CLOSED_MARKER: &str = "ACLOUD_CLOSED_CHILD";

#[test]
fn a_child_opens_no_socket_and_no_file_on_any_kernel() {
    if std::env::var_os(CLOSED_MARKER).is_some() {
        closed_child();
    }
    let status = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "a_child_opens_no_socket_and_no_file_on_any_kernel",
            "--nocapture",
        ])
        .env(CLOSED_MARKER, "1")
        .env(ALLOW_UNCONFINED, "1")
        .status()
        .expect("child");

    assert_eq!(status.code(), Some(0));
}

fn closed_child() -> ! {
    let place_to_reuse = UdpSocket::bind("127.0.0.1:0").expect("a socket before");
    enter(Limits {
        cpu_seconds: 10,
        address_space_bytes: 1024 * 1024 * 1024,
    })
    .expect("entered");
    drop(place_to_reuse);

    let connected = UdpSocket::bind("127.0.0.1:0").is_ok()
        || UnixStream::pair().is_ok()
        || TcpListener::bind("127.0.0.1:0").is_ok();
    let opened = std::fs::File::open("/etc/hostname").is_ok();
    std::process::exit(match (connected, opened) {
        (true, _) => CONNECTED_EXIT,
        (_, true) => OPENED_EXIT,
        _ => 0,
    });
}

const WAITING_MARKER: &str = "ACLOUD_WAITING_CHILD";
const ENTERED: &str = "the child has entered";

#[test]
fn a_child_is_ended_before_the_server_when_memory_runs_out() {
    if std::env::var_os(WAITING_MARKER).is_some() {
        waiting_child();
    }
    let mut child = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "a_child_is_ended_before_the_server_when_memory_runs_out",
            "--nocapture",
        ])
        .env(WAITING_MARKER, "1")
        .env(ALLOW_UNCONFINED, "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("child");
    let said = BufReader::new(child.stdout.take().expect("its words"));
    let has_entered = said
        .lines()
        .map_while(Result::ok)
        .any(|line| line.contains(ENTERED));

    let first = std::fs::read_to_string(format!("/proc/{}/oom_score_adj", child.id()));

    drop(child.stdin.take());
    child.wait().expect("its end");
    assert!(has_entered);
    assert_eq!(first.expect("a score").trim(), "1000");
}

fn waiting_child() -> ! {
    enter(Limits {
        cpu_seconds: 10,
        address_space_bytes: 1024 * 1024 * 1024,
    })
    .expect("entered");
    writeln!(std::io::stdout(), "{ENTERED}").expect("said");
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
    std::process::exit(0);
}
