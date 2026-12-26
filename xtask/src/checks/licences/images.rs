use super::{DATABASE, IMAGES};
use crate::error::Result;
use crate::licences::FILE;
use crate::repo::Repo;
use crate::report::Findings;

const OURS: [&str; 3] = ["LICENSE", "NOTICE", FILE];

pub fn check(repo: &Repo, findings: &mut Findings) -> Result<()> {
    for image in IMAGES {
        findings.scanned += 1;
        let text = repo.read(image)?.unwrap_or_default();
        for problem in image_problems(image, &text) {
            findings.add(
                image,
                1,
                problem,
                "every image carries our licence, our notice and the texts of the others",
            );
        }
        let ignored = repo.read(&format!("{image}.dockerignore"))?;
        for name in ignored.iter().flat_map(|rules| hidden(rules)) {
            findings.add(
                format!("{image}.dockerignore"),
                1,
                format!("{name} does not reach the build"),
                format!("add the line !{name}"),
            );
        }
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
