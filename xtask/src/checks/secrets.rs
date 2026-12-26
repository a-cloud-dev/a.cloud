use crate::error::{Error, Result};
use crate::repo::{Repo, SourceFile};
use crate::report::Findings;
use regex::Regex;

const MAX_BYTES: usize = 1_048_576;
const FIX: &str = "remove it from the file and from git history, rotate the credential, and read it from the environment (see deploy/setup.sh and .env, which is git-ignored).";
const PATTERNS: &[(&str, &str)] = &[
    ("private key", r"-----BEGIN (?:[A-Z]+ )?PRIVATE KEY"),
    ("AWS access key id", r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b"),
    ("GitHub token", r"\bgh[pousr]_[A-Za-z0-9]{36,}\b"),
    (
        "GitHub fine-grained token",
        r"\bgithub_pat_[A-Za-z0-9_]{22,}",
    ),
    ("Slack token", r"\bxox[baprs]-[A-Za-z0-9-]{10,}"),
    ("Stripe live key", r"\b[sr]k_live_[A-Za-z0-9]{16,}"),
    ("Google API key", r"\bAIza[0-9A-Za-z_-]{35}\b"),
    (
        "password inside a connection URL",
        r"\b(?:postgres(?:ql)?|mysql|mongodb|redis|amqp)://[^:/\s@]+:[^@\s$%{<]{3,}@",
    ),
    (
        "literal APP_KEY",
        r#"\bAPP_KEY\s*[:=]\s*["']?[A-Za-z0-9+/=_-]{32,}"#,
    ),
];
const SECRET_FILE_SUFFIXES: &[&str] = &[".pem", ".p12", ".pfx", ".key"];
const SECRET_FILE_NAMES: &[&str] = &["id_rsa", "id_ed25519", "id_ecdsa"];
const PUBLIC_ENV_SUFFIXES: &[&str] = &[".example", ".sample", ".template"];

pub fn run(repo: &Repo) -> Result<Findings> {
    let patterns = compile()?;
    let ignored = repo.read(".gitignore")?.unwrap_or_default();
    let mut findings = Findings::default();
    for rel in repo.list("", &[])? {
        if is_secret_file(&rel) && !is_ignored(&ignored, &rel) {
            findings.add(
                &rel,
                1,
                "file that normally holds a secret is not git-ignored",
                "add it to .gitignore and delete it from the working tree; use deploy/setup.sh to generate .env locally.",
            );
        }
        let Some(text) = repo.read_text_or_skip(&rel)? else {
            continue;
        };
        let file = SourceFile { rel, text };
        if file.text.len() > MAX_BYTES {
            continue;
        }
        findings.scanned += 1;
        scan(&file, &patterns, &mut findings);
    }
    Ok(findings)
}

fn compile() -> Result<Vec<(&'static str, Regex)>> {
    PATTERNS
        .iter()
        .map(|(name, pattern)| {
            Regex::new(pattern)
                .map(|regex| (*name, regex))
                .map_err(|e| Error::new(format!("secret pattern {name}: {e}")))
        })
        .collect()
}

fn scan(file: &SourceFile, patterns: &[(&'static str, Regex)], findings: &mut Findings) {
    for (name, regex) in patterns {
        for found in regex.find_iter(&file.text) {
            findings.at(
                file,
                found.start(),
                format!("looks like a committed secret: {name}"),
                FIX,
            );
        }
    }
}

fn is_secret_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let is_env = name == ".env"
        || (name.starts_with(".env.") && !PUBLIC_ENV_SUFFIXES.iter().any(|s| name.ends_with(s)));
    is_env
        || SECRET_FILE_NAMES.contains(&name)
        || SECRET_FILE_SUFFIXES.iter().any(|s| name.ends_with(s))
}

fn is_ignored(gitignore: &str, rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    gitignore
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.trim_start_matches('/'))
        .any(|pattern| {
            pattern == rel
                || pattern == name
                || rel.starts_with(&format!("{}/", pattern.trim_end_matches('/')))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    fn aws_key() -> String {
        format!("{}{}", "AKIA", "ABCDEFGHIJKLMNOP")
    }

    #[test]
    fn files_under_an_ignored_directory_are_ignored() {
        assert!(is_ignored(
            "/conformance/.run\n",
            "conformance/.run/probe/app.key"
        ));
        assert!(!is_ignored(
            "/conformance/.run\n",
            "conformance/other/app.key"
        ));
    }

    #[test]
    fn committed_keys_fail_with_file_and_line() {
        let key = aws_key();
        let url = format!("{}://u:{}@db/x", "postgres", "hunter2hunter2");
        let dir = fixture(&[
            ("deploy/a.yml", &format!("a: 1\nkey: {key}\n")),
            (
                "crates/x/src/lib.rs",
                &format!("const U: &str = \"{url}\";\n"),
            ),
            ("keys/server.pem", "irrelevant"),
        ]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        let found: Vec<(&str, usize)> = findings
            .violations
            .iter()
            .map(|v| (v.file.as_str(), v.line))
            .collect();
        assert_eq!(
            found,
            [
                ("crates/x/src/lib.rs", 1),
                ("deploy/a.yml", 2),
                ("keys/server.pem", 1)
            ]
        );
    }

    #[test]
    fn placeholders_environment_references_and_ignored_env_files_pass() {
        let dir = fixture(&[
            (".gitignore", ".env\n/target\n"),
            (".env", "APP_KEY=whatever\n"),
            (".env.example", "APP_KEY=\n"),
            (
                "deploy/compose.yml",
                "url: postgres://acloud:${POSTGRES_PASSWORD}@db/acloud\n",
            ),
            (
                "crates/x/src/lib.rs",
                "const U: &str = \"postgres://acloud@127.0.0.1:5499/acloud\";\n",
            ),
        ]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        assert!(!findings.failed(), "{:?}", findings.violations);
    }

    #[test]
    fn private_key_blocks_are_found() {
        let header = format!("-----BEGIN {} KEY-----", "RSA PRIVATE");
        let dir = fixture(&[("a.txt", &format!("{header}\nabc\n"))]);
        assert!(run(&Repo::new(dir.path())).unwrap().failed());
    }
}
