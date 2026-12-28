use super::*;
use crate::ci::plan;

const WORKFLOW: &str = include_str!("../../../.github/workflows/tests.yml");
const NOT_IN_THE_WORKFLOW: [&str; 2] = ["pr title", "web install"];

fn shard(text: &str) -> Shard {
    Shard::parse(text).unwrap()
}

fn names(steps: &[&Step]) -> Vec<&'static str> {
    steps.iter().map(|step| step.name).collect()
}

fn values<'a>(line: &'a str, key: &str) -> Option<Vec<&'a str>> {
    let value = line.trim().strip_prefix(key)?.strip_prefix(": ")?;
    let listed = value.trim_matches(['[', ']']).split(',');
    Some(listed.map(str::trim).collect())
}

fn started_by_the_workflow() -> BTreeSet<String> {
    let mut browsers = Vec::new();
    let mut started = BTreeSet::new();
    for line in WORKFLOW.lines() {
        if let Some(found) = values(line, "browser") {
            browsers = found;
        }
        for step in values(line, "STEPS").into_iter().flatten() {
            match step.strip_suffix("${{ matrix.browser }}") {
                Some(suite) => started.extend(browsers.iter().map(|b| format!("{suite}{b}"))),
                None => {
                    started.insert(step.to_owned());
                }
            }
        }
    }
    started
}

#[test]
fn a_shard_is_one_of_its_count() {
    assert_eq!(
        shard("2/4"),
        Shard {
            number: 2,
            count: 4
        }
    );
    for wrong in ["", "2", "0/4", "5/4", "a/b", "1/0", "-1/2"] {
        assert!(Shard::parse(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn the_shares_together_are_every_test_once() {
    let listing = "b::two: test\na::one: test\nsize: benchmark\n\nc::three: test\na::one: test\n";

    let first = shard("1/2").share(listing);
    let second = shard("2/2").share(listing);

    assert_eq!(first, ["a::one", "c::three"]);
    assert_eq!(second, ["b::two"]);
}

#[test]
fn chosen_steps_are_found_by_name_and_an_unknown_one_names_the_others() {
    let all: Vec<&'static Step> = plan::all().collect();

    let chosen = only(all.clone(), Some("fmt, web lint"), None).unwrap();
    let error = only(all.clone(), Some("lint"), None).unwrap_err();

    assert_eq!(names(&chosen), ["fmt", "web lint"]);
    assert!(error.to_string().contains("web lint"));
    assert_eq!(only(all.clone(), None, None).unwrap().len(), all.len());
}

#[test]
fn only_steps_that_can_be_divided_take_a_shard() {
    let all: Vec<&'static Step> = plan::all().collect();

    assert!(only(all.clone(), Some("test"), Some(shard("1/4"))).is_ok());
    assert!(only(all.clone(), Some("fmt"), Some(shard("1/4"))).is_err());
    assert!(only(all, None, Some(shard("1/4"))).is_err());
}

#[test]
fn the_workflow_starts_every_step_and_no_other() {
    let expected: BTreeSet<String> = plan::all()
        .filter(|step| !NOT_IN_THE_WORKFLOW.contains(&step.name))
        .map(|step| step.name.to_owned())
        .collect();

    assert_eq!(started_by_the_workflow(), expected);
}
