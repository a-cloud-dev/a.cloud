use crate::error::Result;
use crate::licences::{FILE, MADE_FROM, fingerprint};
use crate::repo::Repo;
use crate::report::{Findings, Violation};

const OPEN: &str = "Without a text: ";
const HELD: &str = "Held back: ";
const HELD_IMAGE: &str = "Dockerfile.embed";
const WORKFLOWS: &str = ".github/workflows";
const LINE: &str = "====";
const OURS: [&str; 3] = ["LICENSE", "NOTICE", FILE];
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
    look_at_images(repo, &mut findings)?;
    look_at_file(repo, &mut findings)?;
    look_at_held(repo, &mut findings)?;
    Ok(findings)
}

fn look_at_images(repo: &Repo, findings: &mut Findings) -> Result<()> {
    for image in IMAGES {
        findings.scanned += 1;
        let text = repo.read(image)?.unwrap_or_default();
        for problem in image_problems(image, &text) {
            findings.push(Violation::new(
                image,
                1,
                problem,
                "every image carries our licence, our notice and the texts of the others",
            ));
        }
        let ignored = repo.read(&format!("{image}.dockerignore"))?;
        for name in ignored.iter().flat_map(|rules| hidden(rules)) {
            findings.push(Violation::new(
                format!("{image}.dockerignore"),
                1,
                format!("{name} does not reach the build"),
                format!("add the line !{name}"),
            ));
        }
    }
    Ok(())
}

fn look_at_file(repo: &Repo, findings: &mut Findings) -> Result<()> {
    let text = repo.read(FILE)?.unwrap_or_default();
    findings.scanned += 1;
    let made_from = text
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix(MADE_FROM));
    if made_from != Some(fingerprint(repo)?.as_str()) {
        findings.push(Violation::new(
            FILE,
            1,
            "it does not fit the lock files and the list of exceptions any more",
            "run `cargo xtask licences` and commit the file",
        ));
    }
    for (line, package) in listed(&text, OPEN) {
        findings.push(Violation::new(
            FILE,
            line,
            format!("{package} is shipped without its licence text"),
            "take the text from its repository into vendor/acloud-licences/data, here and in the SDK, then run `cargo xtask licences`",
        ));
    }
    let database = repo.read(DATABASE)?.unwrap_or_default();
    let main = repo.read(IMAGES[0])?.unwrap_or_default();
    for (name, wanted) in [
        ("pgvector", argument(&database, "PGVECTOR_VERSION")),
        ("Rust standard library", argument(&main, "RUST_VERSION")),
    ] {
        if !wanted.is_some_and(|version| text.contains(&format!("\n{name} {version}"))) {
            findings.push(Violation::new(
                FILE,
                1,
                format!("{name} is listed in another version than the image is built with"),
                "correct its version and its texts in the list",
            ));
        }
    }
    Ok(())
}

fn look_at_held(repo: &Repo, findings: &mut Findings) -> Result<()> {
    let text = repo.read(FILE)?.unwrap_or_default();
    let held = listed(&text, HELD);
    if held.is_empty() {
        return Ok(());
    }
    let names: Vec<&str> = held.into_iter().map(|(_, name)| name).collect();
    let names = names.join(", ");
    findings.warn(format!(
        "deploy/{HELD_IMAGE} is not published because of {names}: the reason stands at `held` in vendor/acloud-licences/data/list.toml"
    ));
    for workflow in repo.list(WORKFLOWS, &["yml", "yaml"])? {
        if repo
            .read(&workflow)?
            .is_some_and(|text| text.contains(HELD_IMAGE))
        {
            findings.push(Violation::new(
                workflow,
                1,
                format!("it builds {HELD_IMAGE}, which is held back because of {names}"),
                "publish the image only after the reason in the list is cleared",
            ));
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

fn last_stage(dockerfile: &str) -> &str {
    dockerfile
        .rfind("\nFROM ")
        .map_or(dockerfile, |start| &dockerfile[start..])
}

fn image_problems(image: &str, dockerfile: &str) -> Vec<String> {
    let copied: Vec<&str> = last_stage(dockerfile)
        .lines()
        .filter(|line| line.starts_with("COPY ") && !line.contains("--from="))
        .flat_map(str::split_whitespace)
        .collect();
    let mut problems: Vec<String> = OURS
        .iter()
        .filter(|name| !copied.contains(name))
        .map(|name| format!("{name} is not copied into the image"))
        .collect();
    if image == DATABASE && !dockerfile.contains("/PGVECTOR-LICENSE") {
        problems.push("the licence of pgvector is not taken from its archive".to_owned());
    }
    problems
}

fn hidden(rules: &str) -> Vec<&'static str> {
    let hides_all = rules.lines().any(|line| line == "*");
    OURS.into_iter()
        .filter(|name| {
            hides_all
                && !rules
                    .lines()
                    .any(|line| line.strip_prefix('!') == Some(name))
        })
        .collect()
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
    fn an_image_needs_all_three_files_in_the_stage_that_is_shipped() {
        assert!(image_problems("deploy/Dockerfile", IMAGE).is_empty());

        let only_in_the_builder = IMAGE
            .replace("FROM a AS b", "FROM a")
            .replace("LICENSE NOTICE", "NOTICE");
        assert_eq!(
            image_problems("deploy/Dockerfile", &only_in_the_builder),
            ["LICENSE is not copied into the image"]
        );
        assert_eq!(image_problems(DATABASE, IMAGE).len(), 1);
    }

    #[test]
    fn a_file_the_build_never_sees_is_found() {
        assert_eq!(hidden("*\n!LICENSE\n!NOTICE\n"), [FILE]);
        assert!(hidden("target\n").is_empty());
    }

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

    #[test]
    fn an_image_that_is_held_back_says_why_and_is_not_built_by_a_workflow() {
        let text =
            "T\n\n====\nHeld back: x\n====\n\nONNX Runtime 1 (data, MIT)\n  https://x\n\n====\n";
        let build = "file: deploy/Dockerfile.embed\n";
        let look = |workflow: &str| {
            let dir = fixture(&[(FILE, text), (".github/workflows/release.yml", workflow)]);
            let mut findings = Findings::default();
            look_at_held(&Repo::new(dir.path()), &mut findings).unwrap();
            findings
        };

        let quiet = look("file: deploy/Dockerfile\n");
        assert!(quiet.violations.is_empty());
        assert!(quiet.warnings[0].contains("ONNX Runtime 1"));

        assert_eq!(look(build).violations.len(), 1);
    }
}
