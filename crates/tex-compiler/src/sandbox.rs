use std::{io, path::Path, process::Stdio};
use tokio::process::Command;

const TOOLS: [&str; 6] = [
    "pdflatex",
    "xelatex",
    "lualatex",
    "bibtex",
    "biber",
    "xdvipdfmx",
];

pub async fn probe() -> io::Result<()> {
    for name in TOOLS {
        if !Path::new("/usr/bin").join(name).is_file() {
            return Err(io::Error::other(format!("Missing {name}")));
        }
    }
    let dir = tempfile::tempdir()?;
    if run(dir.path(), "pdflatex", &["--version"]).await? {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "TeX sandbox unavailable: {}",
            std::fs::read_to_string(dir.path().join("compiler.log"))?
        )))
    }
}

pub async fn run(dir: &Path, tool: &str, args: &[&str]) -> io::Result<bool> {
    let output = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("compiler.log"))?;
    let status = Command::new(std::env::current_exe()?)
        .arg(tool)
        .args(args)
        .current_dir(dir)
        .env_clear()
        .env("PATH", "/usr/bin")
        .env("LANG", "C.UTF-8")
        .env("HOME", dir)
        .env("TMPDIR", dir)
        .env("TEXMFVAR", dir.join("texcache"))
        .env("TEXMFCONFIG", dir.join("config"))
        .env("TEXINPUTS", ".:./packages//:")
        .env("openin_any", "p")
        .env("openout_any", "p")
        .env("shell_escape", "f")
        .env("MKTEXPK", "0")
        .env("MKTEXTFM", "0")
        .stdin(Stdio::null())
        .stderr(output.try_clone()?)
        .stdout(output)
        .kill_on_drop(true)
        .status()
        .await?;
    Ok(status.success())
}

#[cfg(not(target_os = "linux"))]
pub fn execute(_: &str) -> io::Result<()> {
    Err(io::Error::other("TeX isolation requires Linux"))
}

#[cfg(target_os = "linux")]
const READ_PATHS: &[&str] = &[
    "/usr",
    "/lib",
    "/lib64",
    "/etc/texmf",
    "/etc/fonts",
    "/var/lib/texmf",
    "/var/cache/fontconfig",
    "/etc/alternatives",
    "/etc/perl",
    "/etc/ld.so.cache",
    "/etc/localtime",
    "/etc/papersize",
    "/dev/urandom",
    "/dev/null",
];

#[cfg(target_os = "linux")]
pub fn execute(tool: &str) -> io::Result<()> {
    use std::os::unix::process::CommandExt;

    if !TOOLS.contains(&tool) {
        return Err(io::Error::other("Unknown TeX engine"));
    }
    for (resource, limit) in [
        (rlimit::Resource::CPU, 35),
        (rlimit::Resource::AS, 1536 * 1024 * 1024),
        (rlimit::Resource::FSIZE, 24 * 1024 * 1024),
        (rlimit::Resource::CORE, 0),
    ] {
        rlimit::setrlimit(resource, limit, limit)?;
    }
    let executable = Path::new("/usr/bin").join(tool);
    restrict(&executable, tool)?;
    Err(std::process::Command::new(executable)
        .args(std::env::args_os().skip(2))
        .exec())
}

#[cfg(target_os = "linux")]
use landlock::{
    ABI, Access, AccessFs, AccessNet, CompatLevel, Compatible, PathBeneath, PathFd, Ruleset,
    RulesetAttr, RulesetCreatedAttr, RulesetStatus, Scope,
};

#[cfg(target_os = "linux")]
fn restrict(executable: &Path, tool: &str) -> io::Result<()> {
    let abi = ABI::V10;
    let read = AccessFs::ReadFile | AccessFs::ReadDir;
    let scratch = read
        | AccessFs::WriteFile
        | AccessFs::Truncate
        | AccessFs::MakeDir
        | AccessFs::MakeReg
        | AccessFs::RemoveFile
        | AccessFs::RemoveDir
        | AccessFs::Refer;
    let mut rules = Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(ABI::V4))
        .and_then(|r| r.handle_access(AccessNet::from_all(ABI::V4)))
        .and_then(|r| {
            r.set_compatibility(CompatLevel::BestEffort)
                .handle_access(AccessFs::from_all(abi))
        })
        .and_then(|r| r.handle_access(AccessNet::from_all(abi)))
        .and_then(|r| r.scope(Scope::from_all(abi)))
        .and_then(Ruleset::create)
        .map_err(io::Error::other)?;
    for &path in READ_PATHS {
        let p = Path::new(path);
        if !p.exists() {
            continue;
        }
        let rights = if p.is_dir() {
            read
        } else if path == "/dev/null" {
            AccessFs::ReadFile | AccessFs::WriteFile
        } else {
            AccessFs::ReadFile.into()
        };
        rules = rules
            .add_rule(PathBeneath::new(
                PathFd::new(p).map_err(io::Error::other)?,
                rights,
            ))
            .map_err(io::Error::other)?;
    }
    rules = rules
        .add_rule(PathBeneath::new(
            PathFd::new(".").map_err(io::Error::other)?,
            scratch,
        ))
        .map_err(io::Error::other)?;
    let rules = permit_tools(rules, executable, tool)?;
    let status = rules.restrict_self().map_err(io::Error::other)?;
    if status.ruleset == RulesetStatus::NotEnforced {
        return Err(io::Error::other("Landlock not enforced"));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn permit_tools(
    mut rules: landlock::RulesetCreated,
    executable: &Path,
    tool: &str,
) -> io::Result<landlock::RulesetCreated> {
    for path in [
        Some(executable),
        #[cfg(target_arch = "x86_64")]
        Some(Path::new("/lib64/ld-linux-x86-64.so.2")),
        #[cfg(target_arch = "aarch64")]
        Some(Path::new("/lib/ld-linux-aarch64.so.1")),
        (tool == "biber").then_some(Path::new("/usr/bin/kpsewhich")),
        (tool == "biber").then_some(Path::new("/usr/bin/perl")),
    ]
    .into_iter()
    .flatten()
    {
        rules = rules
            .add_rule(PathBeneath::new(
                PathFd::new(path).map_err(io::Error::other)?,
                AccessFs::Execute,
            ))
            .map_err(io::Error::other)?;
    }
    Ok(rules)
}
