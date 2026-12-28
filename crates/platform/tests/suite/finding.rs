use acloud_core::iam::{Condition, Effect, Kind, Principal, Resource, RuleFields};
use acloud_core::testing::{plugin_fill, plugin_store as store};

use crate::harness::{Env, NOTES, OTHER};
use crate::search::index;

fn ids(answer: &str) -> Vec<String> {
    assert!(answer.starts_with("ok:"), "{answer}");
    let hits = answer.trim_start_matches("ok:");
    hits.split(';')
        .filter(|hit| !hit.is_empty())
        .map(|hit| hit.split(' ').next().unwrap_or_default().to_owned())
        .collect()
}

async fn find(env: &Env, user: i64, step: &[&str]) -> String {
    env.run(NOTES, user, "main", &[step]).await.remove(0)
}

async fn written(env: &Env) {
    env.notes(&[
        &["register", "page", "p1"],
        &["register", "page", "p2"],
        &["index", "e1", "p1", "Zeppelin hangar"],
        &["index", "e2", "p2", "Balloon hangar"],
    ])
    .await;
    index(env).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_finds_its_own_entries_by_word_and_by_the_start_of_a_title() {
    let env = Env::new().await;
    written(&env).await;

    let word = find(&env, env.ada, &["seek", "zeppelin", "10"]).await;
    let hit = "ok:e1 Zeppelin hangar [Zeppelin hangar body] /pages/p1";
    assert_eq!(word, hit);
    assert_eq!(
        ids(&find(&env, env.ada, &["seek", "body", "10"]).await).len(),
        2
    );
    let others = env
        .run(OTHER, env.ada, "main", &[&["seek", "hangar", "10"]])
        .await;
    assert!(ids(&others[0]).is_empty());
    assert_eq!(
        ids(&find(&env, env.ada, &["seek", "zepp", "10"]).await),
        ["e1"]
    );
    assert_eq!(
        ids(&find(&env, env.ada, &["seek", "hangar", "10"]).await).len(),
        2
    );
    assert_eq!(
        ids(&find(&env, env.ada, &["seek", "hangar", "1"]).await).len(),
        1
    );
    assert_eq!(
        ids(&find(&env, env.ada, &["seek", "hangar", "10", "p2"]).await),
        ["e2"]
    );
    assert!(ids(&find(&env, env.ada, &["seek", "submarine", "10"]).await).is_empty());
    assert!(ids(&find(&env, env.ada, &["seek", "  ", "10"]).await).is_empty());

    env.notes(&[&["unindex", "e1"]]).await;
    index(&env).await;
    assert!(ids(&find(&env, env.ada, &["seek", "zeppelin", "10"]).await).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_search_of_a_plugin_shows_only_what_the_person_may_see() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    written(&env).await;
    assert!(ids(&find(&env, env.bob, &["seek", "hangar", "10"]).await).is_empty());

    env.notes(&[&["grant", "page", "p2", &bob, "read"]]).await;

    assert_eq!(
        ids(&find(&env, env.bob, &["seek", "hangar", "10"]).await),
        ["e2"]
    );
    assert!(ids(&find(&env, env.bob, &["seek", "zeppelin", "10"]).await).is_empty());
}

pub async fn keep_out(env: &Env, page: &str) {
    let number = store::resource_number(&env.cloud.db, "main", NOTES, page)
        .await
        .unwrap();
    let fields = RuleFields {
        name: "keep out".into(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec![format!("plugin:{NOTES}:page:read")],
        principal: Some(Principal::User(env.bob)),
        scope: Some(Resource {
            kind: Kind::Plugin,
            id: number,
        }),
        condition: Condition::Always,
        enabled: true,
    };
    env.cloud
        .iam
        .create_rule(&env.cloud.by(env.ada), &fields)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn hits_a_rule_hides_do_not_use_up_the_page() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    written(&env).await;
    env.notes(&[
        &["grant", "page", "p1", &bob, "read"],
        &["grant", "page", "p2", &bob, "read"],
    ])
    .await;
    let names: Vec<String> = (0..60).map(|at| format!("hidden-{at}")).collect();
    let steps: Vec<[&str; 4]> = names
        .iter()
        .map(|name| ["index", name, "p1", "Glider hangar"])
        .collect();
    let steps: Vec<&[&str]> = steps.iter().map(<[_; 4]>::as_slice).collect();
    env.notes(&steps).await;
    index(&env).await;
    keep_out(&env, "p1").await;

    let hits = find(&env, env.bob, &["seek", "hangar", "1"]).await;

    assert_eq!(ids(&hits), ["e2"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn working_out_what_a_person_can_read_touches_a_few_rows_per_entry() {
    let env = Env::new().await;
    plugin_fill::fill_readable(&env.cloud.db, NOTES, env.ada, 3000)
        .await
        .unwrap();

    let (rows, readable) = plugin_fill::rows_touched_by_readable(&env.cloud.db, env.ada)
        .await
        .unwrap();

    assert_eq!(readable, 3000);
    assert!(rows <= 30 * 3000, "{rows} rows touched");
}

#[tokio::test(flavor = "multi_thread")]
async fn unwanted_words_and_words_in_quotes_count_for_titles_too() {
    let env = Env::new().await;
    written(&env).await;
    env.notes(&[
        &["index", "e3", "p2", "Hangar balloon"],
        &["index", "e4", "p2", "Glider: hangar"],
    ])
    .await;
    index(&env).await;

    for (query, wanted) in [
        ("hangar -balloon", ["e1", "e4"].as_slice()),
        ("hangar -\"balloon hangar\"", &["e1", "e3", "e4"]),
        ("\"balloon hangar\"", &["e2"]),
        ("\"glider hangar\"", &["e4"]),
        ("hangar -body", &[]),
        ("-balloon", &[]),
    ] {
        let mut best = ids(&find(&env, env.ada, &["seek", query, "10"]).await);
        best.sort();
        assert_eq!(best, wanted, "{query}");
        let newest = find(&env, env.ada, &["newest", query, "", "10"]).await;
        let mut newest = ids(newest.trim_end_matches('|'));
        newest.sort();
        assert_eq!(newest, wanted, "{query}");
    }
}
