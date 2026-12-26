use crate::error::Result;
use crate::lex;
use crate::repo::Repo;
use crate::report::{Findings, Violation};
use crate::sources::test_code::is_test_path;
use crate::text::line_of;

const DOORS: [&str; 2] = ["crates/mcp/src/", "server/src/ai/"];
const AS_PERSON: [(&str, &str); 3] = [("Ctx", "person"), ("Actor", "Person"), ("drive", "person")];
const PROBLEM: &str = "an agent acts here as the person himself, with all he may administer";
const FIX: &str = "use Ctx::agent; what the person confirms himself gets its Ctx from the handler.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    for file in repo.files("", &["rs"])? {
        let rel = file.rel.as_str();
        if !DOORS.iter().any(|door| rel.starts_with(door)) || is_test_path(rel) {
            continue;
        }
        findings.scanned += 1;
        for offset in as_person(&file.text) {
            let line = line_of(&file.text, offset);
            findings.push(Violation::new(rel, line, PROBLEM, FIX));
        }
    }
    Ok(findings)
}

fn as_person(text: &str) -> Vec<usize> {
    let Ok(tokens) = lex::tokens(text) else {
        return Vec::new();
    };
    tokens
        .windows(4)
        .filter(|part| part[1].is_punct(':') && part[2].is_punct(':'))
        .filter(|part| {
            AS_PERSON
                .iter()
                .any(|(of, name)| part[0].is_ident(of) && part[3].is_ident(name))
        })
        .map(|part| part[0].start)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::as_person;

    #[test]
    fn an_agent_that_acts_as_the_person_is_found() {
        let text = "fn a() { acloud_base::Ctx::person(id, gate); drive::person(cloud, id); }";

        assert_eq!(as_person(text).len(), 2);
    }

    #[test]
    fn an_agent_that_acts_as_an_agent_is_left_alone() {
        let text = "fn a() { Ctx::agent(id, gate); ctx.person(); }";

        assert_eq!(as_person(text), Vec::<usize>::new());
    }
}
