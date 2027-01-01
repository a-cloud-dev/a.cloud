use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use acloud_base::Ctx;
use acloud_platform::{Claim, Delivery, Work};
use acloud_rights::zones::{
    ExposurePolicy, NetworkZone, OutsideUi, TargetKind, TrustContext, ZoneSnapshot,
};
use acloud_runtime::{Budget, Identity, Val};
use acloud_search::{Among, Kind, Mode, Patience, Query};
use tokio_util::sync::CancellationToken;

use crate::harness::{Env, NOTES, OTHER, SCOPE};

fn now_micros() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(now.as_micros()).unwrap()
}

pub(crate) async fn index(env: &Env) {
    env.capabilities
        .prepare_work(SCOPE, now_micros())
        .await
        .unwrap();
}

fn asked(query: &str) -> Query {
    Query {
        text: query.to_owned(),
        mode: Mode::Full,
        patience: Patience::Longer,
        kinds: vec![Kind::Plugin],
        limit: 20,
        offset: 0,
        after: None,
        before: None,
        within: None,
        now: 1_800_000_000,
    }
}

pub(crate) async fn found(env: &Env, user: i64, query: &str) -> Vec<String> {
    let asked = asked(query);
    let ctx = Ctx::person(user, &env.cloud.iam);
    let search = &env.cloud.search;
    let answer = search.find(&ctx, &Among::EVERYTHING, &asked).await.unwrap();
    assert!(answer.late.is_empty(), "{:?}", answer.late);
    let mut titles: Vec<String> = answer
        .groups
        .into_iter()
        .flat_map(|group| group.hits)
        .map(|hit| format!("{} {}", hit.title, hit.path))
        .collect();
    titles.sort();
    titles
}

#[tokio::test(flavor = "multi_thread")]
async fn an_entry_is_found_only_by_who_may_see_what_it_is_about() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    let put: &[&str] = &["index", "e1", "p1", "Quarterly zeppelin"];
    env.notes(&[&["register", "page", "p1"], &["begin"], put, &["rollback"]])
        .await;
    index(&env).await;
    assert!(found(&env, env.ada, "zeppelin").await.is_empty());

    env.notes(&[put]).await;
    index(&env).await;

    let hit = format!("Quarterly zeppelin /apps/{NOTES}/pages/p1");
    assert_eq!(
        found(&env, env.ada, "zeppelin").await,
        std::slice::from_ref(&hit)
    );
    assert!(found(&env, env.bob, "zeppelin").await.is_empty());

    env.notes(&[&["grant", "page", "p1", &bob, "read"]]).await;
    assert_eq!(found(&env, env.bob, "zeppelin").await, [hit]);

    env.notes(&[&["unindex", "e1"]]).await;
    index(&env).await;
    assert!(found(&env, env.ada, "zeppelin").await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_entry_with_the_sign_zero_is_taken_in_without_it() {
    let env = Env::new().await;
    let put: &[&str] = &["index", "e1", "p1", "Quarterly\0zeppelin"];
    env.notes(&[&["register", "page", "p1"], put]).await;
    index(&env).await;

    let hit = format!("Quarterly zeppelin /apps/{NOTES}/pages/p1");
    assert_eq!(found(&env, env.ada, "zeppelin").await, [hit]);
}

fn closed_outside_the_office(kind: TargetKind, app: &str) -> ZoneSnapshot {
    let zone = |id: &str, rank| NetworkZone {
        id: id.to_owned(),
        label: id.to_owned(),
        rank,
        cidrs: Vec::new(),
        proxy_header_value: String::new(),
    };
    let policy = ExposurePolicy {
        target_kind: kind,
        target_id: app.to_owned(),
        min_zone_id: "office".to_owned(),
        outside_ui: OutsideUi::Hide,
        mask_metadata: true,
        allow_cross_zone_write_only: false,
    };
    ZoneSnapshot {
        zones: vec![zone("public", 0), zone("office", 10)],
        policies: BTreeMap::from([((kind, app.to_owned()), policy)]),
        refused: Vec::new(),
    }
}

async fn told(env: &Env, snapshot: &ZoneSnapshot, rank: i32, query: &str) -> serde_json::Value {
    let trust = TrustContext {
        zone_id: String::new(),
        zone_label: String::new(),
        rank,
        bound_by_container: false,
    };
    let place = (snapshot, &trust);
    let ctx = Ctx::person(env.ada, &env.cloud.iam);
    let answer = env.cloud.find_in_trust(&ctx, &asked(query), place).await;
    let mut told = serde_json::to_value(answer.unwrap()).unwrap();
    told["tookMs"] = 0.into();
    told
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_closed_at_this_place_leaves_no_trace_in_the_search() {
    let env = Env::new().await;
    let put: &[&str] = &["index", "e1", "p1", "Quarterly zeppelin"];
    env.notes(&[&["register", "page", "p1"], put]).await;
    index(&env).await;

    for kind in [TargetKind::App, TargetKind::Plugin] {
        let snapshot = closed_outside_the_office(kind, NOTES);

        let outside = told(&env, &snapshot, 0, "zeppelin").await;
        let unknown = told(&env, &snapshot, 0, "nowhereword").await;
        let inside = told(&env, &snapshot, 10, "zeppelin").await;

        assert_eq!(outside, unknown, "{kind:?}");
        assert_eq!(inside["groups"][0]["total"], 1, "{kind:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn better_ranked_entries_of_others_do_not_crowd_out_what_the_viewer_may_see() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    env.notes(&[
        &["register", "page", "p1"],
        &["register", "page", "p2"],
        &["grant", "page", "p2", &bob, "read"],
        &["index", "shown", "p2", "zeppelin notes"],
    ])
    .await;
    let ids: Vec<String> = (0..200).map(|number| format!("e{number}")).collect();
    let hidden: Vec<[&str; 4]> = ids
        .iter()
        .map(|id| ["index", id.as_str(), "p1", "zeppelin"])
        .collect();
    let steps: Vec<&[&str]> = hidden.iter().map(|step| step.as_slice()).collect();
    env.notes(&steps).await;
    for _ in 0..3 {
        index(&env).await;
    }

    let seen = found(&env, env.bob, "zeppelin").await;

    assert_eq!(seen, [format!("zeppelin notes /apps/{NOTES}/pages/p2")]);
}

async fn claim_sources(env: &Env) -> Vec<Delivery> {
    let running = BTreeMap::new();
    let claim = Claim {
        by: "worker-test",
        running: &running,
        now: now_micros(),
        per_plugin: 100,
        limit: 100,
        helped: &[],
    };
    let mut found = env.capabilities.work.claim(SCOPE, claim).await.unwrap();
    found.retain(|one| matches!(one.work, Work::Source { .. }));
    found.sort_by(|a, b| a.plugin.cmp(&b.plugin));
    found
}

async fn read_source(env: &Env, delivery: &Delivery) {
    let Work::Source { after } = &delivery.work else {
        panic!("not a source");
    };
    let after = after.clone().map(|found| Box::new(Val::String(found)));
    let mut call = env.invocation(&delivery.plugin, env.ada, &delivery.tenant, &[]);
    call.interface = "acloud:platform/search-source@1.0.0".into();
    call.function = "entries".into();
    call.args = vec![Val::Option(after), Val::U32(100)];
    call.caller.identity = Identity::Service(delivery.plugin.as_str().into());
    let budget = Budget {
        timeout: Duration::from_secs(20),
        fuel: 2_000_000_000,
        value_bytes: None,
    };
    let reply = env
        .runtime
        .invoke(call, budget, CancellationToken::new())
        .await
        .unwrap();
    let [Val::Result(Ok(Some(page)))] = reply.results.as_slice() else {
        panic!("the source failed");
    };
    let (entries, next) = acloud_platform::entry_page(page).unwrap();
    env.capabilities
        .search
        .page(delivery, &entries, next.as_deref())
        .await
        .unwrap();
    env.capabilities.work.done(delivery).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_index_is_read_again_page_by_page_from_every_search_source() {
    let env = Env::new().await;
    env.notes(&[&["register", "page", "p1"]]).await;
    env.capabilities
        .search
        .ask_again(SCOPE, "main")
        .await
        .unwrap();

    let first = claim_sources(&env).await;
    let asked: Vec<&str> = first.iter().map(|one| one.plugin.as_str()).collect();
    assert_eq!(asked, [NOTES, OTHER]);
    read_source(&env, &first[0]).await;
    let second = claim_sources(&env).await;
    read_source(&env, &second[0]).await;
    index(&env).await;

    let path = format!("/apps/{NOTES}/pages/p1");
    assert_eq!(
        found(&env, env.ada, "recovered").await,
        [
            format!("Recovered first {path}"),
            format!("Recovered second {path}")
        ]
    );
}
