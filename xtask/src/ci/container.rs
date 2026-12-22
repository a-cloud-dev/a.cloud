use crate::ci::checks::TITLE_VARIABLE;
use crate::ci::env::Env;
use crate::error::{Error, Result};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

pub const GROUPS_VARIABLE: &str = "ACLOUD_CI_GROUPS";
pub const MARKER_VARIABLE: &str = "ACLOUD_CI_CONTAINER";
pub const REPORT_DIR: &str = "target/ci/linux";
pub const INNER: &[&str] = &["cargo", "xtask", "ci", "--linux", "--jobs", "1"];
const DOCKERFILE: &str = "deploy/Dockerfile.ci";
const IMAGE: &str = "acloud-ci:local";
const NETWORK: &str = "acloud-ci-net";
const POSTGRES: &str =
    "postgres:17-alpine@sha256:f2febad71654f3a3a0585a140ec675e31956eb6503418d72f81e5b9a59350ef8";
const CPUS: &str = "6";
const MEMORY: &str = "6g";
const READY_ATTEMPTS: u32 = 120;
const PASSWORD_BYTES: usize = 24;
const VOLUMES: &[(&str, &str)] = &[
    ("acloud-ci-registry", "/usr/local/cargo/registry"),
    ("acloud-ci-git", "/usr/local/cargo/git"),
    ("acloud-ci-src", "/work/src"),
    ("acloud-ci-target", "/work/src/target"),
    ("acloud-ci-target-editor", "/work/src/crates/editor/target"),
    (
        "acloud-ci-target-engines",
        "/work/src/crates/engines/target",
    ),
];

#[derive(Debug)]
struct Names {
    run: String,
    database: String,
    data: String,
}

impl Names {
    fn new(id: u32) -> Self {
        Self {
            run: format!("acloud-ci-run-{id}"),
            database: format!("acloud-ci-db-{id}"),
            data: format!("acloud-ci-pg-{id}"),
        }
    }
}

struct Cleanup<'a> {
    env: &'a Env,
    names: &'a Names,
}

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        let owned: [&[&str]; 2] = [
            &["rm", "--force", &self.names.run, &self.names.database],
            &["volume", "rm", &self.names.data],
        ];
        for args in owned {
            let _ = self.env.command("docker").args(args).output();
        }
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn database_args(names: &Names) -> Vec<String> {
    let data = format!("{}:/var/lib/postgresql/data", names.data);
    strings(&[
        "run",
        "--detach",
        "--name",
        &names.database,
        "--network",
        NETWORK,
        "--env",
        "POSTGRES_USER=acloud",
        "--env",
        "POSTGRES_DB=acloud",
        "--env",
        "POSTGRES_HOST_AUTH_METHOD=scram-sha-256",
        "--env",
        "POSTGRES_INITDB_ARGS=--auth-host=scram-sha-256",
        "--env",
        "POSTGRES_PASSWORD",
        "--volume",
        &data,
        POSTGRES,
        "-c",
        "max_connections=400",
        "-c",
        "fsync=off",
        "-c",
        "jit=off",
    ])
}

fn run_args(names: &Names, forwarded: &[(&str, String)], command: &[String]) -> Vec<String> {
    let mut args = strings(&[
        "run",
        "--interactive",
        "--init",
        "--name",
        &names.run,
        "--network",
        NETWORK,
        "--cpus",
        CPUS,
        "--memory",
        MEMORY,
        "--memory-swap",
        MEMORY,
        "--cap-drop",
        "ALL",
        "--security-opt",
        "no-new-privileges",
        "--env",
        "DATABASE_URL",
    ]);
    for (name, value) in forwarded {
        args.push("--env".to_owned());
        args.push(format!("{name}={value}"));
    }
    for (volume, path) in VOLUMES {
        args.push("--volume".to_owned());
        args.push(format!("{volume}:{path}"));
    }
    args.push(IMAGE.to_owned());
    args.extend_from_slice(command);
    args
}

fn password() -> Result<String> {
    let mut bytes = [0_u8; PASSWORD_BYTES];
    let source = std::path::Path::new("/dev/urandom");
    std::fs::File::open(source)
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(|e| Error::io(source, &e))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn with_credentials(env: &Env, names: &Names, password: &str) -> Env {
    let mut secret = env.clone();
    secret.set("POSTGRES_PASSWORD", password);
    secret.set(
        "DATABASE_URL",
        &format!(
            "postgres://acloud:{password}@{}:5432/acloud",
            names.database
        ),
    );
    secret
}

fn docker(env: &Env, args: &[String]) -> Result<bool> {
    Ok(env.command("docker").args(args).status()?.success())
}

fn require(ok: bool, what: &str) -> Result<()> {
    ok.then_some(())
        .ok_or_else(|| Error::new(format!("{what} failed")))
}

fn git(env: &Env, index: Option<&str>, args: &[&str]) -> Result<String> {
    let mut command = env.command("git");
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    let output = command.args(args).output()?;
    require(output.status.success(), &format!("git {}", args.join(" ")))?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub fn snapshot(env: &Env) -> Result<String> {
    if git(env, None, &["status", "--porcelain"])?.is_empty() {
        return git(env, None, &["rev-parse", "HEAD"]);
    }
    let directory = env.root.join("target/ci");
    std::fs::create_dir_all(&directory).map_err(|e| Error::io(&directory, &e))?;
    let index = directory.join("snapshot.index");
    let index = index.to_string_lossy();
    git(env, Some(&index), &["read-tree", "HEAD"])?;
    git(env, Some(&index), &["add", "--all"])?;
    git(env, Some(&index), &["write-tree"])
}

fn build_image(env: &Env) -> Result<()> {
    let path = env.root.join(DOCKERFILE);
    let file = std::fs::File::open(&path).map_err(|e| Error::io(&path, &e))?;
    let status = env
        .command("docker")
        .args(["build", "--tag", IMAGE, "-"])
        .stdin(Stdio::from(file))
        .status()?;
    require(status.success(), "docker build")
}

fn start_database(env: &Env, names: &Names) -> Result<()> {
    let known = env
        .command("docker")
        .args(["network", "inspect", NETWORK])
        .output()?
        .status
        .success();
    if !known {
        let created = docker(env, &strings(&["network", "create", NETWORK]))?;
        require(created, "docker network create")?;
    }
    require(docker(env, &database_args(names))?, "starting PostgreSQL")?;
    for _ in 0..READY_ATTEMPTS {
        let ready = env
            .command("docker")
            .args(["exec", &names.database, "pg_isready", "-q"])
            .args(["-h", "127.0.0.1", "-U", "acloud", "-d", "acloud"])
            .status()?;
        if ready.success() {
            return Ok(());
        }
        sleep(Duration::from_millis(500));
    }
    Err(Error::new("PostgreSQL in the container did not get ready"))
}

fn feed(env: &Env, revision: &str, args: &[String]) -> Result<bool> {
    let mut archive: Command = env.command("git");
    let mut archive = archive
        .args(["archive", "--format=tar", revision])
        .stdout(Stdio::piped())
        .spawn()?;
    let Some(source) = archive.stdout.take() else {
        return Err(Error::new("git archive gave no output"));
    };
    let status = env
        .command("docker")
        .args(args)
        .stdin(Stdio::from(source))
        .status()?;
    require(archive.wait()?.success(), "git archive")?;
    Ok(status.success())
}

fn collect_reports(env: &Env, names: &Names) -> Result<()> {
    let target = env.root.join(REPORT_DIR);
    std::fs::create_dir_all(&target).map_err(|e| Error::io(&target, &e))?;
    let from = format!("{}:/work/src/target/ci/.", names.run);
    let to = target.to_string_lossy().into_owned();
    require(docker(env, &strings(&["cp", &from, &to]))?, "docker cp")
}

fn client_config(home: &str) -> Result<String> {
    let plugins = format!("{home}/.docker/cli-plugins");
    let config = serde_json::json!({ "cliPluginsExtraDirs": [plugins] });
    serde_json::to_string(&config).map_err(|e| Error::new(format!("docker config: {e}")))
}

fn anonymous(env: &Env) -> Result<Env> {
    let host = match env.get("DOCKER_HOST").filter(|host| !host.is_empty()) {
        Some(host) => host,
        None => env
            .output_line(
                "docker",
                &[
                    "context",
                    "inspect",
                    "--format",
                    "{{.Endpoints.docker.Host}}",
                ],
            )
            .ok_or_else(|| Error::new("no Docker engine: set DOCKER_HOST, see docs/ci.md"))?,
    };
    let directory = env.root.join("target/ci/docker-config");
    std::fs::create_dir_all(&directory).map_err(|e| Error::io(&directory, &e))?;
    let file = directory.join("config.json");
    let home = env.get("HOME").unwrap_or_default();
    std::fs::write(&file, client_config(&home)?).map_err(|e| Error::io(&file, &e))?;
    let mut anonymous = env.clone();
    anonymous.set("DOCKER_CONFIG", &directory.to_string_lossy());
    anonymous.set("DOCKER_CONTEXT", "default");
    anonymous.set("DOCKER_HOST", &host);
    Ok(anonymous)
}

pub fn run(env: &Env, command: &[String]) -> Result<bool> {
    let env = &anonymous(env)?;
    let names = Names::new(std::process::id());
    let revision = snapshot(env)?;
    build_image(env)?;
    let env = &with_credentials(env, &names, &password()?);
    let _cleanup = Cleanup { env, names: &names };
    start_database(env, &names)?;
    let is_checks = command.is_empty();
    let command = if is_checks {
        let script = format!("rm -rf target/ci && exec {}", INNER.join(" "));
        strings(&["sh", "-c", &script])
    } else {
        command.to_vec()
    };
    let forwarded: Vec<(&str, String)> = [GROUPS_VARIABLE, TITLE_VARIABLE]
        .into_iter()
        .filter_map(|name| Some((name, env.get(name)?)))
        .collect();
    writeln!(std::io::stdout(), "container source: {revision}")?;
    let passed = feed(env, &revision, &run_args(&names, &forwarded, &command))?;
    if is_checks {
        collect_reports(env, &names)?;
    }
    Ok(passed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flag_values<'a>(args: &'a [String], flag: &str) -> Vec<&'a str> {
        args.windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1].as_str())
            .collect()
    }

    #[test]
    fn the_containers_get_no_host_paths_ports_or_socket() {
        let names = Names::new(7);
        let run = run_args(&names, &[], &strings(&["true"]));
        for args in [&run, &database_args(&names)] {
            for volume in flag_values(args, "--volume") {
                assert!(volume.starts_with("acloud-ci-"), "{volume}");
            }
            for forbidden in ["--publish", "-p", "--mount", "--privileged"] {
                assert!(!args.iter().any(|arg| arg == forbidden), "{forbidden}");
            }
            assert!(!args.iter().any(|arg| arg.contains("docker.sock")));
        }
        assert_eq!(flag_values(&run, "--cpus"), ["6"]);
        assert_eq!(flag_values(&run, "--memory"), ["6g"]);
        assert!(names.run.starts_with("acloud-ci-") && names.data.starts_with("acloud-ci-"));
    }

    #[test]
    fn the_database_demands_a_password_that_never_shows_in_an_argument() {
        let names = Names::new(7);
        let first = password().unwrap();
        assert_eq!(first.len(), 2 * PASSWORD_BYTES);
        assert_ne!(first, password().unwrap());
        let env = with_credentials(&Env::new(std::path::Path::new(".")), &names, &first);
        assert!(env.get("DATABASE_URL").unwrap().contains(&first));
        assert_eq!(env.get("POSTGRES_PASSWORD"), Some(first.clone()));
        let database = database_args(&names);
        let run = run_args(&names, &[], &[]);
        for args in [&database, &run] {
            assert!(!args.iter().any(|arg| arg.contains(&first)));
            assert!(!args.iter().any(|arg| arg.contains("trust")));
        }
        assert!(database.contains(&"POSTGRES_HOST_AUTH_METHOD=scram-sha-256".to_owned()));
        assert!(flag_values(&run, "--env").contains(&"DATABASE_URL"));
    }

    #[test]
    fn the_docker_client_carries_no_credentials() {
        let config = client_config("/home/someone").unwrap();
        assert!(config.contains("/home/someone/.docker/cli-plugins"));
        for credential in ["credsStore", "credHelpers", "auths"] {
            assert!(!config.contains(credential), "{credential}");
        }
    }

    #[test]
    fn the_image_pins_what_the_checks_need_and_drops_root() {
        let image = include_str!("../../../deploy/Dockerfile.ci");
        for pin in [
            "cargo-deny",
            "--version 0.22.3",
            "--version 0.2.130",
            "pnpm@10.6.3",
            "version_133",
            "postgresql-client-17",
            "USER ci",
        ] {
            assert!(image.contains(pin), "{pin}");
        }
    }
}
