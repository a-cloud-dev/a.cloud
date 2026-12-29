use std::io::Write;
use std::sync::Once;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use acloud_core::iam::{Condition, Effect, Kind, Principal, Resource, RuleFields};
use acloud_core::testing::plugin_fill as fill;
use acloud_core::testing::plugin_secrets;
use acloud_core::testing::plugin_store as store;
use acloud_store::Plan;
use tracing::{Event, Metadata, Subscriber, span};

use crate::connection_secrets::{AT, PLACE, VALUE, connecting, opened};
use crate::harness::{Env, NOTES, migration};
use crate::lists::acting;

const ROUNDS: usize = 200;

static STATEMENTS: AtomicU64 = AtomicU64::new(0);

struct CountStatements;

impl Subscriber for CountStatements {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == "sqlx::query"
    }

    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }

    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}

    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}

    fn event(&self, _: &Event<'_>) {
        STATEMENTS.fetch_add(1, Ordering::Relaxed);
    }

    fn enter(&self, _: &span::Id) {}

    fn exit(&self, _: &span::Id) {}
}

fn count_statements() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| tracing::subscriber::set_global_default(CountStatements).unwrap());
}

fn report(line: &str) {
    writeln!(std::io::stdout(), "{line}").unwrap();
}

fn report_load() {
    let found = std::process::Command::new("uptime").output().unwrap();
    report(String::from_utf8_lossy(&found.stdout).trim());
}

struct Timing {
    statements: u64,
    p50: Duration,
    p95: Duration,
}

async fn timed(call: impl AsyncFn()) -> Timing {
    call().await;
    let before = STATEMENTS.load(Ordering::Relaxed);
    call().await;
    let statements = STATEMENTS.load(Ordering::Relaxed) - before;
    assert!(statements > 0, "statements are not being counted");
    let mut took = Vec::with_capacity(ROUNDS);
    for _ in 0..ROUNDS {
        let start = Instant::now();
        call().await;
        took.push(start.elapsed());
    }
    took.sort_unstable();
    Timing {
        statements,
        p50: took[ROUNDS / 2],
        p95: took[ROUNDS * 95 / 100],
    }
}

fn show(label: &str, timing: &Timing) {
    report(&format!(
        "{label}: {} statements, p50 {:?}, p95 {:?}",
        timing.statements, timing.p50, timing.p95
    ));
}

struct World {
    env: Env,
    group: i64,
    people: Vec<String>,
}

impl World {
    async fn new(resources: i32) -> Self {
        let env = Env::new().await;
        let group = acloud_core::testing::groups::create(&env.cloud, "everyone")
            .await
            .unwrap()
            .id;
        acloud_core::testing::groups::set_members(&env.cloud, group, &[env.bob])
            .await
            .unwrap();
        let wanted = fill::Fill {
            plugin: NOTES,
            kind: "page",
            owner: env.bob,
            group,
            count: resources,
        };
        fill::fill_resources(&env.cloud.db, &wanted).await.unwrap();
        let people = fill::fill_people(&env.cloud.db, 100, group).await.unwrap();
        let people = people.iter().map(i64::to_string).collect();
        fill::analyze(&env.cloud.db).await.unwrap();
        Self { env, group, people }
    }

    async fn add_rules(&self, numbers: std::ops::Range<i32>, resources: i32) {
        for number in numbers {
            let id = format!("r{:06}", number % resources + 1);
            let scope = store::resource_number(&self.env.cloud.db, "main", NOTES, &id)
                .await
                .unwrap();
            let action = if number % 2 == 0 { "write" } else { "read" };
            let principal = if number % 4 < 2 {
                Principal::User(self.env.bob)
            } else {
                Principal::Group(self.group)
            };
            let fields = RuleFields {
                name: format!("measured {number}"),
                description: String::new(),
                effect: Effect::Deny,
                actions: vec![format!("plugin:{NOTES}:page:{action}")],
                principal: Some(principal),
                scope: Some(Resource {
                    kind: Kind::Plugin,
                    id: scope,
                }),
                condition: Condition::Always,
                enabled: true,
            };
            let iam = &self.env.cloud.iam;
            iam.create_rule(&self.env.cloud.by(self.env.ada), &fields)
                .await
                .unwrap();
        }
    }

    async fn measure(&self, label: &str) {
        let by = acting(&self.env, self.env.bob, "main");
        let capabilities = &self.env.capabilities;
        let page = acloud_rights::resources::Resource {
            owner: NOTES.to_owned(),
            kind: "page".to_owned(),
            id: "r000002".to_owned(),
        };
        let listed = timed(async || {
            let found = capabilities
                .resources
                .accessible(&by, "page", "read", None, 100);
            assert!(!found.await.unwrap().resources.is_empty());
        })
        .await;
        show(&format!("{label}, accessible 100"), &listed);
        let asked = timed(async || {
            let found =
                capabilities
                    .resources
                    .allowed(&by, "page", &page.id, "share", &self.people);
            found.await.unwrap();
        })
        .await;
        show(&format!("{label}, allowed 100 people"), &asked);
        let checked = timed(async || {
            capabilities
                .resources
                .check(&by, &page, "write")
                .await
                .unwrap();
        })
        .await;
        show(&format!("{label}, check"), &checked);
    }
}

async fn add_issues(env: &Env) {
    env.sql
        .migrate(
            NOTES,
            &Plan::new(&[migration(1, fill::ISSUES_SCHEMA)], None).unwrap(),
        )
        .await
        .unwrap();
    let schema = store::schema_name(&env.cloud.db, NOTES).await.unwrap();
    fill::fill_issues(&env.cloud.db, &schema).await.unwrap();
    fill::analyze(&env.cloud.db).await.unwrap();
}

async fn every_project(env: &Env) -> String {
    let by = acting(env, env.bob, "main");
    let found = env
        .capabilities
        .resources
        .accessible(&by, "page", "read", None, 1_000)
        .await
        .unwrap();
    let ids: Vec<&str> = found.resources.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids.len(), 1_000);
    format!("t:{}", serde_json::json!(ids))
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run on request on a quiet machine"]
async fn lists_and_questions() {
    count_statements();
    report_load();
    for resources in [10, 1_000, 100_000] {
        let world = World::new(resources).await;
        let mut present = 0;
        for rules in [0, 10, 200] {
            world.add_rules(present..rules, resources).await;
            present = rules;
            let label = format!("{resources} resources, {rules} rules");
            world.measure(&label).await;
        }
    }
    report_load();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run on request on a quiet machine"]
async fn a_page_of_issues_across_a_thousand_projects() {
    count_statements();
    report_load();
    let world = World::new(1_000).await;
    let env = &world.env;
    add_issues(env).await;
    let by = acting(env, env.bob, "main");
    let ids = every_project(env).await;

    let listed = timed(async || {
        let found = env
            .capabilities
            .resources
            .accessible(&by, "page", "read", None, 1_000);
        found.await.unwrap();
    })
    .await;
    let by_ids = timed(async || {
        let lines = env.notes(&[&["q", fill::ISSUES_BY_IDS, &ids]]).await;
        assert!(lines[0].starts_with("ok:100000|"), "{lines:?}");
    })
    .await;
    let by_table = timed(async || {
        let lines = env.notes(&[&["q", fill::ISSUES_BY_MEMBERSHIP]]).await;
        assert!(lines[0].starts_with("ok:100000|"), "{lines:?}");
    })
    .await;

    show("accessible 1000", &listed);
    show("issues by ids", &by_ids);
    show("issues by local memberships", &by_table);
    report_load();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run on request on a quiet machine"]
async fn a_key_among_those_of_a_thousand_people() {
    count_statements();
    report_load();
    let env = connecting().await;
    let db = &env.cloud.db;
    for label in ["alone", "among 20000 keys"] {
        let kept = timed(async || {
            let lines = env
                .as_user(env.ada, &["secret-set-mine", "ada", VALUE, PLACE])
                .await;
            assert!(lines.starts_with("ok"), "{lines:?}");
        })
        .await;
        let found = timed(async || {
            assert!(opened(&env, "ada", AT).await.is_some());
        })
        .await;
        show(&format!("set, {label}"), &kept);
        show(&format!("open, {label}"), &found);
        if label == "alone" {
            let group = acloud_core::testing::groups::create(&env.cloud, "people")
                .await
                .unwrap()
                .id;
            for person in fill::fill_people(db, 1_000, group).await.unwrap() {
                plugin_secrets::fill_secrets(db, NOTES, (PLACE, Some(person)), 20)
                    .await
                    .unwrap();
            }
            fill::analyze(db).await.unwrap();
        }
    }
    report_load();
}
