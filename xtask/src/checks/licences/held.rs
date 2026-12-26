use super::listed;
use crate::error::Result;
use crate::licences::FILE;
use crate::repo::Repo;
use crate::report::Findings;

const HELD: &str = "Held back: ";
const HELD_IMAGE: &str = "Dockerfile.embed";
const WORKFLOWS: &str = ".github/workflows";

pub fn check(repo: &Repo, findings: &mut Findings) -> Result<()> {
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
            findings.add(
                workflow,
                1,
                format!("it builds {HELD_IMAGE}, which is held back because of {names}"),
                "publish the image only after the reason in the list is cleared",
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    #[test]
    fn an_image_that_is_held_back_says_why_and_is_not_built_by_a_workflow() {
        let text =
            "T\n\n====\nHeld back: x\n====\n\nONNX Runtime 1 (data, MIT)\n  https://x\n\n====\n";
        let build = "file: deploy/Dockerfile.embed\n";
        let look = |workflow: &str| {
            let dir = fixture(&[(FILE, text), (".github/workflows/release.yml", workflow)]);
            let mut findings = Findings::default();
            check(&Repo::new(dir.path()), &mut findings).unwrap();
            findings
        };

        let quiet = look("file: deploy/Dockerfile\n");
        assert!(quiet.violations.is_empty());
        assert!(quiet.warnings[0].contains("ONNX Runtime 1"));

        assert_eq!(look(build).violations.len(), 1);
    }
}
