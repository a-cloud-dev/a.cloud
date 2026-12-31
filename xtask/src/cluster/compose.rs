use super::place::{Door, MOST_SERVERS, address};
use crate::error::{Error, Result};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const UP: Duration = Duration::from_secs(300);
const BETWEEN: Duration = Duration::from_millis(250);

#[derive(Clone)]
pub struct Compose {
    folder: PathBuf,
    settings: BTreeMap<String, String>,
}

pub struct Usage {
    pub name: String,
    pub processor: f64,
    pub memory: String,
}

impl Compose {
    pub fn open(root: &Path) -> Result<Self> {
        let folder = root.join("bench/cluster");
        let settings = read(&folder.join(".run/env"))?;
        Ok(Self { folder, settings })
    }

    pub fn with_keys(mut self) -> Result<Self> {
        for (name, bytes, front) in [
            ("POSTGRES_PASSWORD", 24, ""),
            ("GARAGE_RPC_SECRET", 32, ""),
            ("S3_ACCESS_KEY", 12, "GK"),
            ("S3_SECRET_KEY", 32, ""),
            ("PEOPLE_PASSWORD", 16, ""),
        ] {
            if !self.settings.contains_key(name) {
                let value = format!("{front}{}", random_hex(bytes)?);
                self.settings.insert(name.to_owned(), value);
            }
        }
        if !self.settings.contains_key("APP_KEY") {
            let key = crate::smoke::http::base64(&random_hex(16)?);
            self.settings
                .insert("APP_KEY".to_owned(), format!("base64:{key}"));
        }
        self.keep()?;
        Ok(self)
    }

    pub fn set(&mut self, name: &str, value: &str) -> Result<()> {
        self.settings.insert(name.to_owned(), value.to_owned());
        self.keep()
    }

    pub fn setting(&self, name: &str) -> Result<&str> {
        self.settings
            .get(name)
            .map(String::as_str)
            .ok_or_else(|| Error::new(format!("{name} is not set: run `cargo xtask cluster up`")))
    }

    fn keep(&self) -> Result<()> {
        let file = self.folder.join(".run/env");
        fs::create_dir_all(self.folder.join(".run"))?;
        let mut text = String::new();
        for (name, value) in &self.settings {
            let _ = writeln!(text, "{name}={value}");
        }
        fs::write(&file, text)?;
        only_for_the_owner(&file)
    }

    pub fn run(&self, args: &[&str]) -> Result<String> {
        let output = Command::new("docker")
            .args(["compose", "--env-file", ".run/env", "-f", "compose.yml"])
            .args(args)
            .current_dir(&self.folder)
            .stdin(Stdio::null())
            .output()
            .map_err(|cause| Error::new(format!("docker does not start: {cause}")))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        Err(Error::new(format!(
            "docker compose {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }

    pub fn start(&self, number: usize) -> Result<Duration> {
        let begun = Instant::now();
        self.run(&["up", "-d", "--no-deps", &server(number)])?;
        wait_until_up(number)?;
        Ok(begun.elapsed())
    }

    pub fn kill(&self, number: usize) -> Result<()> {
        self.run(&["kill", &server(number)]).map(drop)
    }

    pub fn stop(&self, number: usize) -> Result<()> {
        self.run(&["stop", &server(number)]).map(drop)
    }

    pub fn only_servers(&self, wanted: &[usize]) -> Result<()> {
        for number in (1..=MOST_SERVERS).filter(|number| !wanted.contains(number)) {
            self.stop(number)?;
        }
        for number in wanted {
            self.start(*number)?;
        }
        Ok(())
    }

    pub fn running(&self) -> Result<Vec<usize>> {
        let names = self.run(&["ps", "--services", "--status", "running"])?;
        Ok(names
            .lines()
            .filter_map(|name| name.trim().strip_prefix("server-")?.parse().ok())
            .collect())
    }

    pub fn ask(&self, file: &str) -> Result<Vec<i64>> {
        let question = fs::read_to_string(self.folder.join(file))?;
        let answer = self.run(&[
            "exec",
            "-T",
            "db",
            "psql",
            "-U",
            "acloud",
            "-d",
            "acloud",
            "-At",
            "-F",
            " ",
            "-c",
            question.trim(),
        ])?;
        answer
            .split_whitespace()
            .map(|number| {
                number
                    .parse()
                    .map_err(|_| Error::new(format!("{file} answered `{}`", answer.trim())))
            })
            .collect()
    }

    pub fn usage(&self) -> Result<Vec<Usage>> {
        let text = self.run(&["stats", "--no-stream", "--format", "json"])?;
        text.lines()
            .filter(|line| !line.trim().is_empty())
            .map(usage_of)
            .collect()
    }

    pub fn missing_images(&self) -> Result<Vec<String>> {
        let wanted = self.run(&["config", "--images"])?;
        let mut missing = Vec::new();
        for image in wanted.lines().filter(|line| !line.is_empty()) {
            let found = Command::new("docker")
                .args(["image", "inspect", image])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?;
            if !found.success() && !missing.contains(&image.to_owned()) {
                missing.push(image.to_owned());
            }
        }
        Ok(missing)
    }
}

pub fn server(number: usize) -> String {
    format!("server-{number}")
}

pub fn is_up(number: usize) -> bool {
    let url = format!("{}/up", address(Door::Server(number)));
    ureq::get(&url)
        .config()
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .call()
        .is_ok()
}

pub fn wait_until_up(number: usize) -> Result<()> {
    let begun = Instant::now();
    while begun.elapsed() < UP {
        if is_up(number) {
            return Ok(());
        }
        sleep(BETWEEN);
    }
    Err(Error::new(format!(
        "{} is not up after {} seconds; `docker compose logs {}` in bench/cluster says why",
        server(number),
        UP.as_secs(),
        server(number)
    )))
}

fn usage_of(line: &str) -> Result<Usage> {
    let found: serde_json::Value = serde_json::from_str(line)
        .map_err(|error| Error::new(format!("docker stats: {error}: {line}")))?;
    let text = |name: &str| found[name].as_str().unwrap_or_default().to_owned();
    Ok(Usage {
        name: text("Name")
            .trim_start_matches("acloud-cluster-")
            .trim_end_matches("-1")
            .to_owned(),
        processor: text("CPUPerc").trim_end_matches('%').parse().unwrap_or(0.0),
        memory: text("MemUsage")
            .split('/')
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned(),
    })
}

fn read(file: &Path) -> Result<BTreeMap<String, String>> {
    if !file.exists() {
        return Ok(BTreeMap::new());
    }
    let text = fs::read_to_string(file).map_err(|error| Error::io(file, &error))?;
    Ok(text
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect())
}

fn random_hex(bytes: usize) -> Result<String> {
    let mut found = vec![0_u8; bytes];
    fs::File::open("/dev/urandom")?.read_exact(&mut found)?;
    Ok(found.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    }))
}

#[cfg(unix)]
fn only_for_the_owner(file: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(file, fs::Permissions::from_mode(0o600)).map_err(Error::from)
}

#[cfg(not(unix))]
fn only_for_the_owner(_: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_docker_says_about_a_container_is_read() {
        let line = r#"{"Name":"acloud-cluster-server-2-1","CPUPerc":"183.20%","MemUsage":"412.3MiB / 1GiB"}"#;

        let found = usage_of(line).unwrap();

        assert_eq!(found.name, "server-2");
        assert!((found.processor - 183.2).abs() < 0.001);
        assert_eq!(found.memory, "412.3MiB");
    }

    #[test]
    fn keys_are_made_once_and_kept() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("bench/cluster")).unwrap();

        let first = Compose::open(root.path()).unwrap().with_keys().unwrap();
        let second = Compose::open(root.path()).unwrap().with_keys().unwrap();

        assert_eq!(first.settings, second.settings);
        assert_eq!(first.setting("S3_ACCESS_KEY").unwrap().len(), 26);
        assert!(first.setting("NOTHING").is_err());
    }
}
