use std::collections::BTreeSet;

use crate::error::Result;
use crate::lex;
use crate::repo::Repo;
use crate::report::Findings;

use super::apps::{Function, constants_writing, functions, leading_to, writers};

const APPS: &str = "crates/apps";
const PLATFORM: &str = "crates/platform";
pub(super) const DOORS: [&str; 6] = [
    "destroy",
    "enter",
    "enter_everything",
    "enter_pool",
    "enter_source",
    "enter_to_adopt",
];
const OF_AN_APP: [&str; 4] = [
    "plugin_component_settings",
    "plugin_keys",
    "plugin_secrets",
    "plugin_servers",
];
const PAST_THE_DOOR: [(&str, &str, &str); 22] = [
    (
        APPS,
        "begin_run",
        "it only notes that a set is being applied",
    ),
    (APPS, "end_run", "it only notes that a set was applied"),
    (
        APPS,
        "give_up_runs",
        "it undoes only what an apply of a server that is gone brought",
    ),
    (
        APPS,
        "give_up_set",
        "it undoes only what an apply brought that an administrator ends, and only people may",
    ),
    (
        APPS,
        "undo_run",
        "it undoes only what a failed change of the manager itself brought, also when its key has ended",
    ),
    (APPS, "plan_switch", "it only looks and rolls back"),
    (
        APPS,
        "preview",
        "it only looks, in a snapshot that cannot write",
    ),
    (
        APPS,
        "remove_outdated",
        "it tidies away versions that no app uses, also those of managed apps",
    ),
    (
        APPS,
        "forget",
        "it forgets an app that is no longer installed, so nobody manages it",
    ),
    (
        APPS,
        "record_sync",
        "reading a source changes no app and no address",
    ),
    (
        APPS,
        "still_current",
        "reading a source changes no app and no address",
    ),
    (
        APPS,
        "keep_index",
        "a source may withdraw its apps and switch them off, also managed ones",
    ),
    (
        APPS,
        "tell_silence",
        "it only tells the administrators that a source is silent",
    ),
    (
        APPS,
        "tell_future_date",
        "it only tells the administrators that a date lies in the future",
    ),
    (
        APPS,
        "set_token",
        "a token is never in the file of a manager, so an administrator enters it, no manager can",
    ),
    (
        APPS,
        "forget_token",
        "a token is never in the file of a manager, so an administrator removes it, no manager can",
    ),
    (
        APPS,
        "replace",
        "pictures of a source are read with its index",
    ),
    (
        APPS,
        "stop",
        "the emergency: an administrator may always switch off and withdraw",
    ),
    (
        APPS,
        "hand_back",
        "an administrator ends the emergency, no manager can",
    ),
    (
        APPS,
        "allow_again",
        "an administrator lets a manager begin again, no manager can",
    ),
    (
        APPS,
        "end",
        "an administrator may always end the management",
    ),
    (
        PLATFORM,
        "purge_app",
        "it deletes what a removed app left, so nobody manages it, and refuses keys",
    ),
];

pub(super) fn judge(repo: &Repo, findings: &mut Findings) -> Result<()> {
    for root in [APPS, PLATFORM] {
        if repo.dir_exists(root) {
            judge_crate(repo, root, findings)?;
        }
    }
    Ok(())
}

fn judge_crate(repo: &Repo, root: &str, findings: &mut Findings) -> Result<()> {
    let mut read = Vec::new();
    let mut statements = BTreeSet::new();
    for file in repo.files(&format!("{root}/src"), &["rs"])? {
        let tokens = lex::tokens(&file.text).unwrap_or_default();
        let own = constants_writing(repo, root, &tokens, |table| OF_AN_APP.contains(&table))?;
        let functions = functions(repo, root, &tokens)?;
        let writing = functions.iter().filter(|one| !one.uses.is_disjoint(&own));
        statements.extend(writing.map(|one| one.name.clone()));
        read.push((file, functions));
    }
    let all = read.iter().flat_map(|(_, functions)| functions);
    let changing = if root == APPS {
        writers(all.clone())
    } else {
        leading_to(all.clone(), statements)
    };
    let doors = DOORS.map(str::to_owned).into();
    let asking = leading_to(all, doors);
    for (file, functions) in &read {
        for function in functions {
            if is_past(root, function, &changing, &asking) {
                findings.at(
                    file,
                    function.start,
                    format!("{} changes an app past the door", function.name),
                    "call acloud_apps::door::enter before the first write, or add it to PAST_THE_DOOR in xtask with its reason.",
                );
            }
        }
    }
    Ok(())
}

fn is_past(
    root: &str,
    function: &Function,
    changing: &BTreeSet<String>,
    asking: &BTreeSet<String>,
) -> bool {
    let name = function.name.as_str();
    let is_excused = PAST_THE_DOOR
        .iter()
        .any(|(at, excused, _)| *at == root && *excused == name);
    function.is_offered
        && function.takes.contains("By")
        && changing.contains(name)
        && !asking.contains(name)
        && !DOORS.contains(&name)
        && !is_excused
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::found;

    fn run(repo: &Repo) -> Result<Findings> {
        let mut findings = Findings::default();
        judge(repo, &mut findings)?;
        Ok(findings)
    }

    fn problems(path: &str, source: &str) -> Vec<String> {
        found(run, &[(path, source)])
            .violations
            .into_iter()
            .map(|violation| violation.problem)
            .collect()
    }

    const TURN: &str = "const OFF: &str = \"UPDATE TABLE SET changed = false\";
        async fn off(c: &mut PgConnection) { sqlx::query(OFF).execute(c).await }
        pub async fn turn(tx: &mut Tx, by: &By<'_>) { ASKED off(c).await }";

    fn of(table: &str, asked: &str) -> String {
        TURN.replace("TABLE", table).replace("ASKED", asked)
    }

    const ENTERED: &str = "enter(c, app, by).await?;";

    #[test]
    fn a_writer_of_apps_goes_through_the_door() {
        let at = "crates/apps/src/a.rs";

        for asked in ["", "by.administering(c).await?;", "ask.enter(c);"] {
            assert_eq!(
                problems(at, &of("plugins", asked)),
                ["turn changes an app past the door"],
                "{asked}"
            );
        }
        assert!(problems(at, &of("plugins", ENTERED)).is_empty());
    }

    #[test]
    fn a_writer_of_what_the_platform_keeps_for_an_app_does_too() {
        let at = "crates/platform/src/a.rs";

        assert_eq!(
            problems(at, &of("plugin_secrets", "")),
            ["turn changes an app past the door"]
        );
        assert!(problems(at, &of("plugin_secrets", ENTERED)).is_empty());
        assert!(problems(at, &of("plugin_work", "")).is_empty());
    }
}
