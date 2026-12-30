#![expect(clippy::expect_used)]

use std::path::Path;

fn deploy_file(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("deploy")
        .join(name);

    std::fs::read_to_string(path).expect("deploy file")
}

#[test]
fn the_default_compose_file_trusts_no_proxy_and_the_traefik_file_only_its_own_subnet() {
    let base = deploy_file("compose.yml");
    let traefik = deploy_file("compose.traefik.yml");

    assert!(base.contains("TRUSTED_PROXIES: ${TRUSTED_PROXIES:-}"));
    assert!(traefik.contains("TRUSTED_PROXIES: ${ACLOUD_EDGE_SUBNET:-172.31.250.0/24}"));
    for private in ["172.16.0.0/12", "10.0.0.0/8", "192.168.0.0/16"] {
        for file in [
            &base,
            &traefik,
            &deploy_file("demo.env"),
            &deploy_file("docker-compose.enterprise.yml"),
        ] {
            assert!(!file.contains(private), "{private} is trusted somewhere");
        }
    }
}

#[test]
fn the_event_bus_of_the_trial_with_several_servers_takes_nobody_without_a_password() {
    let cluster = deploy_file("docker-compose.enterprise.yml");
    assert!(cluster.contains("EVENT_BUS_URL: nats://acloud:${NATS_PASSWORD:?"));
    assert!(cluster.contains(r#""--user", "acloud", "--pass", "${NATS_PASSWORD:?"#));
    assert!(!cluster.contains("8222"));
}

#[test]
fn every_image_in_the_deployment_files_is_pinned_by_digest() {
    for name in ["Dockerfile", "compose.yml", "compose.demo.yml"] {
        for line in deploy_file(name).lines() {
            let reference = line
                .trim()
                .strip_prefix("image: ")
                .or_else(|| line.trim().strip_prefix("FROM "));
            let Some(reference) = reference else { continue };
            let image = reference
                .split_whitespace()
                .find(|part| !part.starts_with("--"))
                .unwrap_or_default();
            let is_internal = image.starts_with("${ACLOUD_IMAGE")
                || image.starts_with("${ACLOUD_DB_IMAGE")
                || ["chef", "builder", "planner", "web", "layout"].contains(&image);
            assert!(
                is_internal || image.contains("@sha256:"),
                "{name}: {image} is not pinned"
            );
        }
    }
}

#[test]
fn the_demo_never_mounts_the_docker_socket_into_traefik() {
    let demo = deploy_file("compose.demo.yml");
    let traefik = demo.split("  traefik:").nth(1).expect("traefik service");

    assert!(!traefik.contains("docker.sock"));
    assert!(demo.contains("not for production") || demo.contains("Not for production"));
}

#[test]
fn copies_and_parts_of_uploads_leave_room_in_every_data_folder_in_memory() {
    let compose = deploy_file("docker-compose.enterprise.yml");
    let number = |text: &str| text.parse::<u64>().expect("a number");
    let shared = |start: &str| {
        let mut lines = compose.lines().map(str::trim);
        let value = lines.find_map(|line| line.strip_prefix(start));
        number(value.expect("a setting").trim_end_matches('}'))
    };
    let copies = shared("S3_COPY_BYTES: ${S3_COPY_BYTES:-");
    let part = shared("S3_PART_BYTES: ");
    let bound = |line: &str| line.strip_prefix("S3_PARTS_AT_ONCE: ").map(number);
    let places = shared("S3_PARTS_AT_ONCE: ");
    assert!(places >= 8);
    let mut own = None;
    let mut checked = 0;
    for line in compose.lines().map(str::trim) {
        own = bound(line).or(own);
        let folder = line.strip_prefix("- /data:size=");
        if let Some((size, _)) = folder.and_then(|rest| rest.split_once("m,")) {
            let used = copies + own.take().unwrap_or(places) * part;
            assert!(used <= number(size) * 1024 * 1024 / 4 * 3, "{size} MB");
            checked += 1;
        }
    }

    assert_eq!(checked, 3);
}

#[test]
fn every_server_with_its_data_in_memory_keeps_ready_apps_on_a_volume_of_its_own() {
    let compose = deploy_file("docker-compose.enterprise.yml");
    let mounts: Vec<&str> = compose
        .lines()
        .filter_map(|line| line.trim().strip_suffix(":/data/ready-apps"))
        .collect();
    let distinct: std::collections::BTreeSet<&str> = mounts.iter().copied().collect();

    assert_eq!(mounts.len(), compose.matches("- /data:size=").count());
    assert_eq!(distinct.len(), mounts.len());
    assert!(deploy_file("Dockerfile").contains("/layout/data/ready-apps"));
}

#[test]
fn a_service_with_a_published_port_starts_once() {
    let cluster = deploy_file("docker-compose.enterprise.yml");

    for service in ["web-public", "web-vpn"] {
        let text = cluster
            .split(&format!("\n  {service}:\n"))
            .nth(1)
            .and_then(|rest| rest.split("\n\n").next())
            .expect("service");
        assert!(text.contains(":8080\""), "{service} publishes no port");
        assert!(!text.contains("replicas:"), "{service} may start several");
    }
}

#[test]
fn every_published_port_is_open_to_this_machine_only() {
    for name in ["compose.yml", "docker-compose.enterprise.yml"] {
        let file = deploy_file(name);
        let ports: Vec<&str> = file
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("- \"") && line.ends_with(":8080\""))
            .collect();
        assert!(!ports.is_empty(), "{name} publishes nothing");
        for port in ports {
            assert!(port.contains("127.0.0.1"), "{name}: {port}");
        }
    }
}

#[test]
fn the_trial_with_several_servers_has_a_project_of_its_own() {
    assert!(deploy_file("docker-compose.enterprise.yml").starts_with("name: acloud-enterprise\n"));
    assert!(
        deploy_file("../docs/services.md")
            .contains("-p acloud-enterprise -f deploy/docker-compose.enterprise.yml")
    );
}

#[test]
fn no_script_gives_a_password_on_the_command_line() {
    for script in [
        "conformance/serve-ours.sh",
        "conformance/run-ours.sh",
        "conformance/serve-cluster.sh",
        "conformance/run-demo-soak.sh",
        "bench/run.sh",
    ] {
        let path = format!("{}/../{script}", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(path).expect(script);
        let creating: Vec<&str> = text
            .lines()
            .filter(|line| line.contains("user:create"))
            .collect();
        assert!(!creating.is_empty(), "{script}");
        for line in creating {
            assert!(line.contains("--password-stdin"), "{script}: {line}");
        }
    }
}

fn operating_page() -> String {
    deploy_file("../docs/install.md")
}

#[test]
fn the_operating_page_names_only_files_and_settings_that_exist() {
    let page = operating_page();
    let known: String = [
        "setup.sh",
        "compose.yml",
        "compose.traefik.yml",
        "compose.demo.yml",
        "demo.env",
    ]
    .map(deploy_file)
    .concat();

    let words = || page.split(|c: char| !(c.is_ascii_alphanumeric() || "/._-".contains(c)));
    for file in words().filter(|word| word.starts_with("deploy/")) {
        let file = file.trim_end_matches('.').trim_start_matches("deploy/");
        assert!(
            file == ".env" || !deploy_file(file).is_empty(),
            "{file} is named but empty"
        );
    }
    let settings = words().map(|word| word.trim_matches('.')).filter(|word| {
        word.contains('_') && word.chars().all(|c| c.is_ascii_uppercase() || c == '_')
    });
    let mut seen = 0;
    for setting in settings {
        seen += 1;
        assert!(
            known.contains(setting),
            "{setting} is in no deployment file"
        );
    }
    assert!(seen > 10);
}

fn docker_that(folder: &Path, answers: &str) {
    use std::os::unix::fs::PermissionsExt as _;
    let program = folder.join("docker");
    let script = format!(
        "#!/bin/sh\necho \"$@\" > \"{}/asked\"\nexit {answers}\n",
        folder.display()
    );
    std::fs::write(&program, script).expect("write");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).expect("mode");
}

fn run_setup(folder: &Path, arguments: &[&str]) -> bool {
    let path = std::env::var("PATH").unwrap_or_default();
    std::process::Command::new("sh")
        .env("PATH", format!("{}:{path}", folder.display()))
        .arg(folder.join("setup.sh"))
        .args(arguments)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .expect("setup.sh")
        .success()
}

fn kept(folder: &Path, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(folder.join(".env")).expect(".env");
    let start = format!("{name}=");
    let mut found = text.lines().filter_map(|line| line.strip_prefix(&start));
    let value = found.next().map(str::to_owned);
    assert!(found.next().is_none(), "{name} is there twice");
    value
}

fn set_up() -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("folder");
    std::fs::write(folder.path().join("setup.sh"), deploy_file("setup.sh")).expect("copy");
    folder
}

#[test]
fn the_setup_script_changes_the_main_key_and_loses_nothing() {
    let folder = set_up();
    let at = folder.path();
    assert!(!run_setup(at, &["new-key"]), "there is no key to change");
    assert!(run_setup(at, &["https://cloud.example.test"]));
    let [first, password, address] =
        ["APP_KEY", "POSTGRES_PASSWORD", "APP_URL"].map(|name| kept(at, name));

    assert!(run_setup(at, &["new-key"]));
    let second = kept(at, "APP_KEY");
    assert!(second.is_some() && second != first);
    assert!(!run_setup(at, &["new-key"]), "the old key would be lost");

    let now = [
        "APP_KEY",
        "APP_PREVIOUS_KEYS",
        "POSTGRES_PASSWORD",
        "APP_URL",
    ];
    assert_eq!(
        now.map(|name| kept(at, name)),
        [second, first, password, address]
    );
}

#[test]
fn the_setup_script_forgets_the_old_key_only_once_every_secret_has_the_new_one() {
    let folder = set_up();
    let at = folder.path();
    assert!(run_setup(at, &[]) && run_setup(at, &["new-key"]));
    let new = kept(at, "APP_KEY");

    docker_that(at, "1");
    assert!(!run_setup(at, &["forget-old-key"]), "not all are renewed");
    assert!(kept(at, "APP_PREVIOUS_KEYS").is_some());
    docker_that(at, "0");
    assert!(run_setup(at, &["forget-old-key"]));

    let asked = std::fs::read_to_string(at.join("asked")).expect("asked");
    assert!(
        asked.trim().ends_with("run --rm -T acloud key:check"),
        "{asked}"
    );
    assert_eq!(
        ["APP_KEY", "APP_PREVIOUS_KEYS"].map(|name| kept(at, name)),
        [new, None]
    );
    assert!(!at.join(".env.tmp").exists());
}
