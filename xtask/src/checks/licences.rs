mod held;
mod images;

use crate::error::Result;
use crate::licences::{FILE, MADE_FROM, fingerprint};
use crate::repo::Repo;
use crate::report::Findings;

const OPEN: &str = "Without a text: ";
const LINE: &str = "====";
const IMAGES: [&str; 3] = [
    "deploy/Dockerfile",
    "deploy/Dockerfile.db",
    "deploy/Dockerfile.embed",
];
const DATABASE: &str = "deploy/Dockerfile.db";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    if !repo.file_exists("Cargo.lock") || !repo.dir_exists("deploy") {
        findings.skip("deploy");
        return Ok(findings);
    }
    images::check(repo, &mut findings)?;
    look_at_file(repo, &mut findings)?;
    held::check(repo, &mut findings)?;
    Ok(findings)
}

fn look_at_file(repo: &Repo, findings: &mut Findings) -> Result<()> {
    let text = repo.read(FILE)?.unwrap_or_default();
    findings.scanned += 1;
    let made_from = text
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix(MADE_FROM));
    if made_from != Some(fingerprint(repo)?.as_str()) {
        findings.add(
            FILE,
            1,
            "it does not fit the lock files and the list of exceptions any more",
            "run `cargo xtask licences` and commit the file",
        );
    }
    for (line, package) in listed(&text, OPEN) {
        findings.add(
            FILE,
            line,
            format!("{package} is shipped without its licence text"),
            "take the text from its repository into vendor/acloud-licences/data, here and in the SDK, then run `cargo xtask licences`",
        );
    }
    let database = repo.read(DATABASE)?.unwrap_or_default();
    let main = repo.read(IMAGES[0])?.unwrap_or_default();
    for (name, wanted) in [
        ("pgvector", argument(&database, "PGVECTOR_VERSION")),
        ("Rust standard library", argument(&main, "RUST_VERSION")),
    ] {
        if !wanted.is_some_and(|version| text.contains(&format!("\n{name} {version}"))) {
            findings.add(
                FILE,
                1,
                format!("{name} is listed in another version than the image is built with"),
                "correct its version and its texts in the list",
            );
        }
    }
    Ok(())
}

fn argument<'a>(dockerfile: &'a str, name: &str) -> Option<&'a str> {
    dockerfile.lines().find_map(|line| {
        line.strip_prefix("ARG ")?
            .strip_prefix(name)?
            .strip_prefix('=')
    })
}

fn listed<'a>(text: &'a str, section: &str) -> Vec<(usize, &'a str)> {
    text.lines()
        .enumerate()
        .skip_while(|(_, line)| !line.starts_with(section))
        .skip(3)
        .take_while(|(_, line)| !line.starts_with(LINE))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with(' '))
        .map(|(index, line)| (index + 1, line))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const IMAGE: &str =
        "FROM a AS b\nCOPY LICENSE x\nFROM c\nCOPY LICENSE NOTICE THIRD-PARTY-LICENCES.txt /app/\n";

    #[test]
    fn open_packages_are_named_with_their_line() {
        let text = "T\n\n====\nWithout a text: x\n====\n\nptr 1.0 (Rust, MIT)\n  https://x\n\n====\n\nMIT\n";

        assert_eq!(listed(text, OPEN), [(7, "ptr 1.0 (Rust, MIT)")]);
        assert!(listed("nothing", OPEN).is_empty());
    }

    #[test]
    fn a_file_that_no_longer_fits_the_lock_files_is_red() {
        let dir = fixture(&[
            ("Cargo.lock", "version = 4\n"),
            ("Cargo.toml", "[workspace]"),
            ("server/Cargo.toml", ""),
            ("server/pnpm-lock.yaml", "x"),
            ("server/package.json", "{}"),
            (
                "deploy/Dockerfile",
                &format!("ARG RUST_VERSION=1.99\n{IMAGE}"),
            ),
            ("deploy/Dockerfile.embed", IMAGE),
            (
                "deploy/Dockerfile.db",
                &format!("ARG PGVECTOR_VERSION=0.8.1\n{IMAGE}COPY --from=b /PGVECTOR-LICENSE /\n"),
            ),
        ]);
        let repo = Repo::new(dir.path());
        let parts = "T\n\npgvector 0.8.1 (\nRust standard library 1.99.0 (\n";
        let fitting = format!("{parts}{MADE_FROM}{}\n", fingerprint(&repo).unwrap());
        std::fs::write(dir.path().join(FILE), fitting).unwrap();
        assert!(run(&repo).unwrap().violations.is_empty());

        std::fs::write(dir.path().join("server/pnpm-lock.yaml"), "y").unwrap();

        let found = run(&repo).unwrap().violations;
        assert_eq!(found.len(), 1);
        assert!(found[0].problem.contains("does not fit"));
    }
}
