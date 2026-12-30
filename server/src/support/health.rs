use std::net::IpAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use acloud_core::health::{Check, Status};
use acloud_render::Protection;
use tokio::net::TcpStream;

const PROBE_TIMEOUT: Duration = Duration::from_secs(3);

pub fn binary(id: &'static str, program: &Path) -> Check {
    let path = program.display().to_string();
    match std::fs::metadata(program) {
        Ok(found) if found.is_file() && found.permissions().mode() & 0o111 != 0 => {
            Check::new(id, Status::Ok, vec![("path", path)])
        }
        Ok(_) => Check::new(
            id,
            Status::Error,
            vec![("path", path), ("error", "not executable".to_owned())],
        ),
        Err(error) => Check::new(
            id,
            Status::Error,
            vec![("path", path), ("error", error.to_string())],
        ),
    }
}

pub fn forwarding(relay: Option<IpAddr>) -> Check {
    match relay {
        None => Check::new("forwarding", Status::Ok, Vec::new()),
        Some(proxy) => Check::new(
            "forwarding",
            Status::Warning,
            vec![("address", proxy.to_string())],
        ),
    }
}

pub fn sandbox(protection: Protection) -> Check {
    let (status, lacks) = match protection {
        Protection::Complete => return Check::new("sandbox", Status::Ok, Vec::new()),
        Protection::WithoutSignals => (Status::Warning, "signals"),
        Protection::WithoutFilesAndSignals => (Status::Warning, "files"),
        Protection::Refused => (Status::Error, "refused"),
        Protection::Missing => (Status::Error, "missing"),
    };
    Check::new("sandbox", status, vec![("lacks", lacks.to_owned())])
}

pub fn address_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let host = rest
        .split(['/', '?'])
        .next()
        .filter(|host| !host.is_empty())?;
    if host.contains(':') {
        return Some(host.to_owned());
    }
    let port = if matches!(scheme, "wss" | "https") {
        443
    } else {
        80
    };
    Some(format!("{host}:{port}"))
}

pub async fn reachable(id: &'static str, url: &str) -> Check {
    let Some(address) = address_of(url) else {
        return Check::new(
            id,
            Status::Error,
            vec![("error", "the address is not a valid URL".to_owned())],
        );
    };
    match tokio::time::timeout(PROBE_TIMEOUT, TcpStream::connect(&address)).await {
        Ok(Ok(_)) => Check::new(id, Status::Ok, vec![("address", address)]),
        Ok(Err(error)) => Check::new(
            id,
            Status::Error,
            vec![("address", address), ("error", error.to_string())],
        ),
        Err(_) => Check::new(
            id,
            Status::Error,
            vec![("address", address), ("error", "timeout".to_owned())],
        ),
    }
}

pub fn version() -> Check {
    let started = std::fs::metadata("/proc/self")
        .and_then(|found| found.modified())
        .ok()
        .and_then(|time| time.elapsed().ok())
        .map_or(0, |elapsed| elapsed.as_secs());
    Check::new(
        "version",
        Status::Ok,
        vec![
            ("version", env!("CARGO_PKG_VERSION").to_owned()),
            ("uptimeSeconds", started.to_string()),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_binary_is_an_error_naming_the_path() {
        let check = binary("renderer", Path::new("/nonexistent/acloud-render"));
        assert_eq!(check.status, Status::Error);
        assert!(
            check
                .facts
                .iter()
                .any(|(key, value)| *key == "path" && value.contains("acloud-render"))
        );
    }

    #[test]
    fn an_executable_file_passes_and_a_plain_file_does_not() {
        let directory = tempfile::tempdir().unwrap();
        let program = directory.path().join("tool");
        std::fs::write(&program, "x").unwrap();
        assert_eq!(binary("t", &program).status, Status::Error);
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(binary("t", &program).status, Status::Ok);
    }

    #[test]
    fn an_older_kernel_is_a_warning_and_one_without_protection_an_error() {
        let found = |protection| {
            let check = sandbox(protection);
            (check.status, check.facts.first().map(|fact| fact.1.clone()))
        };
        let lacks = |what: &str| Some(what.to_owned());

        assert_eq!(found(Protection::Complete), (Status::Ok, None));
        let without_signals = found(Protection::WithoutSignals);
        assert_eq!(without_signals, (Status::Warning, lacks("signals")));
        let without_files = found(Protection::WithoutFilesAndSignals);
        assert_eq!(without_files, (Status::Warning, lacks("files")));
        assert_eq!(
            found(Protection::Refused),
            (Status::Error, lacks("refused"))
        );
        assert_eq!(
            found(Protection::Missing),
            (Status::Error, lacks("missing"))
        );
    }

    #[test]
    fn addresses_get_default_ports() {
        assert_eq!(
            address_of("wss://live.example.org").as_deref(),
            Some("live.example.org:443")
        );
        assert_eq!(address_of("ws://live:7880/x").as_deref(), Some("live:7880"));
        assert_eq!(address_of("nonsense"), None);
    }

    #[tokio::test]
    async fn an_unreachable_server_is_an_error_within_the_timeout() {
        let check = reachable("service", "ws://127.0.0.1:9").await;
        assert_eq!(check.status, Status::Error);
    }
}
