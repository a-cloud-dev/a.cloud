use std::collections::BTreeSet;
use std::ops::Range;

use crate::error::Result;
use crate::lex::{self, Kind, Token, matching_close};
use crate::repo::{Repo, SourceFile};
use crate::report::Findings;
use crate::sources::test_code::{cfg_test_ranges, is_test_path};

const ACTIONS: &str = "server/resources/js/features/audit/actions.ts";
const LIST: &str = "AUDIT_ACTIONS = [";
const TESTING: &str = "/testing/";
const RECORDERS: [&str; 4] = ["event", "record", "record_by", "record_from"];
const FIELD: &str = "action";
const FIX: &str = "add it to AUDIT_ACTIONS and AUDIT_APPS in server/resources/js/features/audit/actions.ts and write its label and its sentence in both languages; a name that is no action belongs into OTHER_NAMES in xtask.";
const OTHER_NAMES: [(&str, &str); 8] = [
    (
        "files.share.unlock",
        "what was refused, kept in the details of iam.denied",
    ),
    ("component.wasm", "a file in the package of an app"),
    ("ai.settings", "a setting"),
    ("iam.manage", "a permission"),
    ("person.theme", "a setting"),
    ("person.removed", "an event for apps"),
    ("file.changed", "an event for apps"),
    ("file.removed", "an event for apps"),
];
const BEGINNINGS: [Beginning; 1] = [Beginning {
    text: "component.secret_of_person.",
    told_by: "plugin_tell_of_secret",
    endings: &["set", "replace", "remove"],
}];
const SETTINGS: [&str; 9] = [
    "instance.apps_off",
    "instance.language",
    "instance.name",
    "instance.nextcloud_clients",
    "instance.own_position",
    "instance.start_page",
    "search.backfill",
    "search.embeddings.",
    "search.rerank.",
];

struct Beginning {
    text: &'static str,
    told_by: &'static str,
    endings: &'static [&'static str],
}

struct Name {
    text: String,
    start: usize,
    is_recorded: bool,
}

pub(super) fn judge(repo: &Repo, findings: &mut Findings) -> Result<()> {
    let Some(text) = repo.read(ACTIONS)? else {
        return Ok(());
    };
    let known = listed(&text);
    if known.is_empty() {
        findings.add(ACTIONS, 1, "has no list AUDIT_ACTIONS", FIX);
        return Ok(());
    }
    let families: BTreeSet<&str> = known.iter().filter_map(|name| family(name)).collect();
    for dir in ["crates", "server/src"] {
        for file in repo.files(dir, &["rs", "sql"])? {
            if is_test_path(&file.rel) || file.rel.contains(TESTING) {
                continue;
            }
            findings.scanned += 1;
            for name in names(&file).into_iter().flat_map(complete) {
                let is_action = name.is_recorded
                    || family(&name.text).is_some_and(|family| families.contains(family));
                if is_action && !known.contains(name.text.as_str()) && !is_other(&name.text) {
                    let problem = format!("the audit page has no sentence for {}", name.text);
                    findings.at(&file, name.start, problem, FIX);
                }
            }
        }
    }
    Ok(())
}

fn listed(text: &str) -> BTreeSet<&str> {
    let after = text.split_once(LIST).map_or("", |(_, after)| after);
    let list = after.split_once(']').map_or("", |(list, _)| list);
    list.split('\'').skip(1).step_by(2).collect()
}

fn family(name: &str) -> Option<&str> {
    name.split_once('.').map(|(family, _)| family)
}

fn complete(name: Name) -> Vec<Name> {
    let Some(beginning) = BEGINNINGS.iter().find(|one| one.text == name.text) else {
        return vec![name];
    };
    let whole = |ending: &&str| Name {
        text: format!("{}{ending}", beginning.text),
        ..name
    };
    beginning.endings.iter().map(whole).collect()
}

fn is_other(name: &str) -> bool {
    OTHER_NAMES.iter().any(|(other, _)| *other == name)
        || SETTINGS.iter().any(|setting| name.starts_with(setting))
}

fn is_name(text: &str) -> bool {
    let is_plain = |one: char| one.is_ascii_lowercase() || one == '_' || one == '.';
    let has_family = family(text).is_some_and(|family| !family.is_empty());
    has_family && text.chars().all(is_plain)
}

fn names(file: &SourceFile) -> Vec<Name> {
    if file.rel.ends_with(".sql") {
        return in_sql(&file.text);
    }
    let tokens = lex::tokens(&file.text).unwrap_or_default();
    let recorded = recorded(&tokens);
    let tests = cfg_test_ranges(&tokens);
    let is_test = |index| {
        tests
            .iter()
            .any(|(open, close)| (*open..*close).contains(&index))
    };
    let named = tokens.iter().enumerate().flat_map(|(index, token)| {
        let text = token.string_value().filter(|_| !is_test(index));
        let text = text.unwrap_or_default();
        if !is_name(&text) {
            let start = token.start;
            let within = in_sql(&text).into_iter();
            return within.map(|name| Name { start, ..name }).collect();
        }
        vec![Name {
            text,
            start: token.start,
            is_recorded: is_field(&tokens, index)
                || recorded.iter().any(|call| call.contains(&index)),
        }]
    });
    named.collect()
}

fn in_sql(text: &str) -> Vec<Name> {
    let mut start = 0;
    let mut found = Vec::new();
    for (place, part) in text.split('\'').enumerate() {
        if place % 2 == 1 && is_name(part) {
            found.push(Name {
                text: part.to_owned(),
                start,
                is_recorded: false,
            });
        }
        start += part.len() + 1;
    }
    found.extend(BEGINNINGS.iter().flat_map(|one| told_in_parts(text, one)));
    found
}

fn told_in_parts(text: &str, beginning: &Beginning) -> Vec<Name> {
    let calls = text.match_indices(beginning.told_by);
    let endings = calls.flat_map(|(start, _)| {
        let after = &text[start + beginning.told_by.len()..];
        let quoted = arguments(after).split('\'').skip(1).step_by(2);
        quoted.map(move |ending| Name {
            text: format!("{}{ending}", beginning.text),
            start,
            is_recorded: true,
        })
    });
    endings.collect()
}

fn arguments(after: &str) -> &str {
    let mut depth = 0;
    let end = after.find(|one| {
        depth += match one {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        depth <= 0
    });
    &after[..end.unwrap_or(after.len())]
}

fn is_field(tokens: &[Token], index: usize) -> bool {
    index >= 2 && tokens[index - 2].is_ident(FIELD) && tokens[index - 1].kind == Kind::Punct(':')
}

fn recorded(tokens: &[Token]) -> Vec<Range<usize>> {
    let calls = tokens.windows(2).enumerate().filter_map(|(index, pair)| {
        let name = pair[0].ident().filter(|_| pair[1].is_open('('))?;
        let is_new_event = name == "new"
            && index >= 3
            && tokens[index - 3].is_ident("Event")
            && tokens[index - 1].kind == Kind::Punct(':');
        let is_recorder = is_new_event || RECORDERS.contains(&name);
        let close = matching_close(tokens, index + 1).filter(|_| is_recorder)?;
        Some(index + 1..close)
    });
    calls.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const KNOWN: &str =
        "export const AUDIT_ACTIONS = [\n  'app.open',\n  'app.key.set',\n] as const";

    fn problems(path: &str, text: &str) -> Vec<String> {
        problems_among(KNOWN, path, text)
    }

    fn problems_among(known: &str, path: &str, text: &str) -> Vec<String> {
        let mut findings = Findings::default();
        let dir = fixture(&[(ACTIONS, known), (path, text)]);
        judge(&Repo::new(dir.path()), &mut findings).unwrap();
        let violations = findings.violations.into_iter();
        violations.map(|violation| violation.problem).collect()
    }

    fn without_a_sentence(name: &str) -> Vec<String> {
        vec![format!("the audit page has no sentence for {name}")]
    }

    #[test]
    fn an_action_without_a_sentence_fails() {
        for (text, name) in [
            ("fn f() { let action = \"app.close\"; }", "app.close"),
            (
                "fn f() { Event::new(None, \"new.thing\", Ok); }",
                "new.thing",
            ),
            (
                "fn f() { record_by(tx, by, \"new.thing\", app); }",
                "new.thing",
            ),
            ("fn f() { Entry { action: \"new.thing\" }; }", "new.thing"),
        ] {
            assert_eq!(
                problems("crates/a/src/b.rs", text),
                without_a_sentence(name)
            );
        }
        let text = "VALUES ('', 'app.close', 'ok')";
        let found = problems("crates/a/migrations/1.sql", text);
        assert_eq!(found, without_a_sentence("app.close"));
        for beginning in ["app.lock.", "app.key."] {
            let text = format!("VALUES ('{beginning}' || what)");
            let found = problems("crates/a/migrations/1.sql", &text);
            assert_eq!(found, without_a_sentence(beginning));
        }
        let text = "const Q: &str = \"INSERT INTO a VALUES ('app.close', 'ok')\";";
        let found = problems("crates/a/src/b.rs", text);
        assert_eq!(found, without_a_sentence("app.close"));
    }

    #[test]
    fn known_actions_other_names_and_tests_pass() {
        for (path, text) in [
            ("crates/a/src/b.rs", "fn f() { let action = \"app.open\"; }"),
            (
                "crates/a/src/b.rs",
                "fn f() { let host = \"example.org\"; }",
            ),
            (
                "crates/a/src/b.rs",
                "fn f() { let file = \"component.wasm\"; }",
            ),
            (
                "crates/a/tests/b.rs",
                "fn f() { let action = \"app.close\"; }",
            ),
            (
                "crates/a/src/b.rs",
                "#[cfg(test)] mod tests { fn f() { let action = \"app.close\"; } }",
            ),
            (
                "crates/a/src/b.rs",
                "const Q: &str = \"SELECT 'app.open', 'it''s app.close'\";",
            ),
        ] {
            assert_eq!(problems(path, text), Vec::<String>::new(), "{text}");
        }
    }

    const TOLD_IN_PARTS: &str = "export const AUDIT_ACTIONS = ['component.secret_of_person.set', 'component.secret_of_person.remove'] as const";

    fn problems_of_secrets(text: &str) -> Vec<String> {
        let path = "crates/a/migrations/1.sql";
        problems_among(TOLD_IN_PARTS, path, text)
    }

    #[test]
    fn every_ending_of_a_beginning_needs_a_sentence() {
        let missing = without_a_sentence("component.secret_of_person.replace");

        let found = problems_of_secrets("VALUES ('component.secret_of_person.' || what)");
        assert_eq!(found, missing);

        let call = "PERFORM public.plugin_tell_of_secret(a, (b), CASE WHEN c THEN 'replace' ELSE 'set' END, d); SELECT 'else'";
        assert_eq!(problems_of_secrets(call), missing);

        let call = "PERFORM plugin_tell_of_secret(a, 'remove', b)";
        assert_eq!(problems_of_secrets(call), Vec::<String>::new());
    }
}
