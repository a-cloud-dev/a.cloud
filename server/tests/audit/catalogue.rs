use std::collections::BTreeSet;
use std::path::Path;

use acloud_api::{ROUTES, Trail};

fn listed() -> BTreeSet<String> {
    let actions = "resources/js/features/audit/actions.ts";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(actions);
    let text = std::fs::read_to_string(path).expect("actions.ts");
    let list = text.split("] as const").next().expect("list");
    let names = list.split('\'').skip(1).step_by(2);
    names.map(str::to_owned).collect()
}

#[test]
fn every_action_a_route_records_has_a_sentence_in_the_audit_page() {
    let known = listed();
    let recorded = ROUTES.iter().filter_map(|route| match route.trail? {
        Trail::ByRoute { action, .. }
        | Trail::ByCore { action, .. }
        | Trail::ByHandler { action } => Some(action),
        Trail::Nothing { .. } => None,
    });
    let missing: BTreeSet<&str> = recorded.filter(|action| !known.contains(*action)).collect();

    assert!(
        missing.is_empty(),
        "add a label and a sentence for {missing:?} in features/audit/actions.ts and i18n/*/audit.ts"
    );
}
