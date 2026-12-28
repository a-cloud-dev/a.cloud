use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::manifests;

const FILES: [&str; 2] = ["deploy/compose.yml", "deploy/docker-compose.enterprise.yml"];
const SETTING: &str = "${ACLOUD_VERSION";
const MARK: &str = "# x-release-please-version";
const PROBLEM: &str = "this image does not default to the version of this release";
const GUIDES: [&str; 3] = ["README.md", "docs/install.md", "site/index.html"];
const CLONE: &str = "--branch v";
const START: &str = "x-release-please-start-version";
const END: &str = "x-release-please-end";
const OLD: &str = "this command does not fetch the version of this release";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let version = manifests::parse(repo, ".")?.and_then(|(_, root)| version_of(&root));
    let Some(version) = version else {
        findings.skip("Cargo.toml has no workspace version");
        return Ok(findings);
    };
    let wanted = format!("{SETTING}:-{version}}}");
    for name in FILES {
        let Some(text) = repo.read(name)? else {
            findings.skip(format!("{name} does not exist"));
            continue;
        };
        findings.scanned += 1;
        for (index, line) in text.lines().enumerate() {
            if line.contains(SETTING) && !(line.contains(&wanted) && line.ends_with(MARK)) {
                let fix = format!("write {wanted} and end the line with `{MARK}`.");
                findings.add(name, index + 1, PROBLEM, fix);
            }
        }
    }
    guides(repo, &version, &mut findings)?;
    Ok(findings)
}

fn guides(repo: &Repo, version: &str, findings: &mut Findings) -> Result<()> {
    let wanted = format!("{CLONE}{version} ");
    for name in GUIDES {
        let Some(text) = repo.read(name)? else {
            continue;
        };
        findings.scanned += 1;
        let mut is_raised = false;
        for (index, line) in text.lines().enumerate() {
            is_raised = line.contains(START) || is_raised && !line.contains(END);
            if line.contains(CLONE) && !(is_raised && line.contains(&wanted)) {
                let fix = format!("write {wanted}and keep it between {START} and {END}.");
                findings.add(name, index + 1, OLD, fix);
            }
        }
    }
    Ok(())
}

fn version_of(root: &toml::Table) -> Option<String> {
    root.get("workspace")?
        .get("package")?
        .get("version")?
        .as_str()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    fn lines_found(image: &str) -> Vec<usize> {
        let manifest = "[workspace.package]\nversion = \"1.2.3\"\n";
        let compose = format!("services:\n  image: {image}\n");
        let dir = fixture(&[("Cargo.toml", manifest), (FILES[0], &compose)]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        findings.violations.iter().map(|found| found.line).collect()
    }

    #[test]
    fn an_image_defaults_to_the_version_of_the_release() {
        let right = "a.cloud:${ACLOUD_VERSION:-1.2.3} # x-release-please-version";

        assert!(lines_found(right).is_empty());
    }

    #[test]
    fn another_default_or_a_line_the_release_does_not_raise_is_found() {
        for wrong in [
            "a.cloud:${ACLOUD_VERSION:-latest} # x-release-please-version",
            "a.cloud:${ACLOUD_VERSION} # x-release-please-version",
            "a.cloud:${ACLOUD_VERSION:-1.2.3}",
        ] {
            assert_eq!(lines_found(wrong), [2], "{wrong}");
        }
    }

    #[test]
    fn a_guide_fetches_the_version_the_release_raises() {
        let manifest = "[workspace.package]\nversion = \"1.2.3\"\n";
        let marked = |version: &str| {
            format!("<!-- {START} -->\ngit clone --branch v{version} x\n<!-- {END} -->\n")
        };
        let outside = marked("1.2.3") + "git clone --branch v1.2.3 x\n";
        for (text, wrong) in [
            (marked("1.2.3"), vec![]),
            (marked("1.2.2"), vec![2]),
            (outside, vec![4]),
        ] {
            let dir = fixture(&[("Cargo.toml", manifest), (GUIDES[0], &text)]);
            let findings = run(&Repo::new(dir.path())).unwrap();
            let found = findings.violations.iter().map(|found| found.line);
            assert_eq!(found.collect::<Vec<_>>(), wrong, "{text}");
        }
    }
}
