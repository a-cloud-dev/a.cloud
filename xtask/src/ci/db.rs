use crate::ci::env::Env;
use crate::error::{Error, Result};
use std::io::Write;
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Stdio;

pub const PORT: u16 = 5499;
pub const URL: &str = "postgres://acloud@127.0.0.1:5499/acloud";
const HOMEBREW: &str = "/opt/homebrew/opt/postgresql@17/bin";
const INSTALL: &str = "brew install postgresql@17";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Stop,
    Status,
}

pub fn parse(word: Option<&str>) -> Result<Action> {
    match word {
        Some("start") => Ok(Action::Start),
        Some("stop") => Ok(Action::Stop),
        Some("status") => Ok(Action::Status),
        _ => Err(Error::new("usage: cargo xtask ci-db start|stop|status")),
    }
}

fn data_dir(env: &Env) -> PathBuf {
    env.state.join("pg")
}

fn program(name: &str) -> String {
    let bundled = Path::new(HOMEBREW).join(name);
    if bundled.is_file() {
        bundled.to_string_lossy().into_owned()
    } else {
        name.to_owned()
    }
}

fn require_server(env: &Env) -> Result<()> {
    let version = env.output_line(&program("pg_ctl"), &["--version"]);
    if version.as_deref().is_some_and(|v| v.contains(") 17.")) {
        return Ok(());
    }
    Err(Error::new(format!(
        "PostgreSQL 17 is missing; install: {INSTALL}"
    )))
}

fn running(env: &Env) -> bool {
    env.command(&program("pg_ctl"))
        .arg("-D")
        .arg(data_dir(env))
        .arg("status")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn checked(env: &Env, name: &str, args: &[&str]) -> Result<()> {
    let output = env
        .command(&program(name))
        .env("LC_ALL", "C")
        .args(args)
        .stdin(Stdio::null())
        .output()?;
    let errors = String::from_utf8_lossy(&output.stderr);
    if output.status.success() || errors.contains("already exists") {
        return Ok(());
    }
    Err(Error::new(format!("{name} failed: {}", errors.trim())))
}

fn initialise(env: &Env, data: &str) -> Result<()> {
    checked(
        env,
        "initdb",
        &[
            "-D",
            data,
            "-U",
            "acloud",
            "--auth=trust",
            "--locale=C",
            "--encoding=UTF8",
        ],
    )?;
    let config = data_dir(env).join("postgresql.conf");
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&config)
        .map_err(|e| Error::io(&config, &e))?;
    write!(
        file,
        "\nport = {PORT}\nlisten_addresses = '127.0.0.1'\nunix_socket_directories = ''\nmax_connections = 400\nfsync = off\njit = off\n"
    )?;
    Ok(())
}

pub fn start(env: &Env) -> Result<()> {
    require_server(env)?;
    if running(env) {
        return Ok(());
    }
    if TcpStream::connect((Ipv4Addr::LOCALHOST, PORT)).is_ok() {
        return Err(Error::new(format!(
            "port {PORT} belongs to a server that is not {}; it is left alone",
            data_dir(env).display()
        )));
    }
    std::fs::create_dir_all(&env.state).map_err(|e| Error::io(&env.state, &e))?;
    let data = data_dir(env).to_string_lossy().into_owned();
    if !data_dir(env).join("PG_VERSION").is_file() {
        initialise(env, &data)?;
    }
    let log = env.state.join("pg.log").to_string_lossy().into_owned();
    let status = env
        .command(&program("pg_ctl"))
        .env("LC_ALL", "C")
        .args(["-D", &data, "-l", &log, "-w", "start"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()?;
    if !status.success() {
        return Err(Error::new(format!("PostgreSQL did not start, see {log}")));
    }
    let port = PORT.to_string();
    checked(
        env,
        "createdb",
        &["-h", "127.0.0.1", "-p", &port, "-U", "acloud", "acloud"],
    )
}

pub fn run(env: &Env, action: Action, out: &mut impl Write) -> Result<bool> {
    let data = data_dir(env);
    match action {
        Action::Start => {
            start(env)?;
            writeln!(out, "running: {URL} ({})", data.display())?;
            Ok(true)
        }
        Action::Stop => {
            if running(env) {
                let data = data.to_string_lossy().into_owned();
                checked(env, "pg_ctl", &["-D", &data, "-m", "fast", "-w", "stop"])?;
            }
            writeln!(out, "stopped: {}", data.display())?;
            Ok(true)
        }
        Action::Status => {
            let up = running(env);
            let word = if up { "running" } else { "stopped" };
            writeln!(out, "{word}: {URL} ({})", data.display())?;
            Ok(up)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_actions_are_accepted() {
        assert_eq!(parse(Some("start")).unwrap(), Action::Start);
        assert_eq!(parse(Some("stop")).unwrap(), Action::Stop);
        assert_eq!(parse(Some("status")).unwrap(), Action::Status);
        assert!(parse(Some("destroy")).is_err());
        assert!(parse(None).is_err());
    }

    #[test]
    fn the_url_names_the_private_port() {
        assert!(URL.contains(&format!(":{PORT}/")));
    }
}
