use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const ALLOW_UNCONFINED: &str = "ACLOUD_ALLOW_UNCONFINED";
const REMOVED: &[&str] = &["CARGO_TARGET_DIR", "STALLED_EACH", ALLOW_UNCONFINED];
const DEFAULT_BUILD_JOBS: &str = "5";

#[derive(Clone, Debug)]
pub struct Env {
    pub root: PathBuf,
    pub state: PathBuf,
    vars: Vec<(String, OsString)>,
}

impl Env {
    pub fn new(root: &Path) -> Self {
        let state = state_dir(root);
        let mut search = vec![state.join("tools/bin")];
        if let Some(path) = std::env::var_os("PATH") {
            search.extend(std::env::split_paths(&path));
        }
        let mut vars = vec![
            ("CI".to_owned(), OsString::from("true")),
            ("CARGO_INCREMENTAL".to_owned(), OsString::from("0")),
            (
                "CARGO_PROFILE_DEV_DEBUG".to_owned(),
                OsString::from("line-tables-only"),
            ),
            ("LARAVEL_BYPASS_ENV_CHECK".to_owned(), OsString::from("1")),
        ];
        if let Ok(path) = std::env::join_paths(search) {
            vars.push(("PATH".to_owned(), path));
        }
        if std::env::var_os("CARGO_BUILD_JOBS").is_none() {
            vars.push((
                "CARGO_BUILD_JOBS".to_owned(),
                OsString::from(DEFAULT_BUILD_JOBS),
            ));
        }
        Self {
            root: root.to_path_buf(),
            state,
            vars,
        }
    }

    pub fn set(&mut self, name: &str, value: &str) {
        self.vars.retain(|(existing, _)| existing != name);
        self.vars.push((name.to_owned(), value.into()));
    }

    pub fn get(&self, name: &str) -> Option<String> {
        self.vars
            .iter()
            .find(|(existing, _)| existing == name)
            .map(|(_, value)| value.to_string_lossy().into_owned())
            .or_else(|| std::env::var(name).ok())
    }

    pub fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command.current_dir(&self.root);
        for name in REMOVED {
            command.env_remove(name);
        }
        command.envs(self.vars.iter().map(|(name, value)| (name, value)));
        command
    }

    pub fn output_line(&self, program: &str, args: &[&str]) -> Option<String> {
        let output = self.command(program).args(args).output().ok()?;
        if !output.status.success() {
            return None;
        }
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .map(|line| line.trim().to_owned())
    }
}

fn state_dir(root: &Path) -> PathBuf {
    if let Some(dir) = std::env::var_os("ACLOUD_CI_HOME") {
        return PathBuf::from(dir);
    }
    let common = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| PathBuf::from(String::from_utf8_lossy(&output.stdout).trim()));
    common
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(root)
        .join(".claude/worktrees/.local-ci")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=ci", "-c", "user.email=ci@example.invalid"])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    fn linked_worktrees_share_one_state_directory() {
        let dir = fixture(&[("main/file", "")]);
        let main = dir.path().join("main");
        git(&main, &["init", "--quiet"]);
        git(&main, &["add", "--all"]);
        git(&main, &["commit", "--quiet", "-m", "base"]);
        git(&main, &["worktree", "add", "--quiet", "../linked"]);
        assert_eq!(state_dir(&main), state_dir(&dir.path().join("linked")));
        assert!(state_dir(&main).ends_with(".claude/worktrees/.local-ci"));
    }
}
