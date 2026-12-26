use std::cell::Cell;
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

use acloud_core::access::Origin;
use acloud_core::capabilities::{Capabilities, HeldRoom, HeldStream};
use acloud_core::files::Permissions;
use acloud_core::identity::{NewLoginSession, SessionKey};
use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
use acloud_core::testing::plugin_fill::{analyze, fill_people};
use serde_json::json;
use sqlx::PgPool;
use tokio::sync::Semaphore;
use tracing::{Event, Metadata, Subscriber, span};

use crate::rights::{Stage, staged};
use crate::support::{SCOPE, TestResult};

const PLUGIN: &str = "middle";
const DIGEST: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const ROUNDS: usize = 20;
const QUESTIONS_AT_ONCE: usize = 2;

thread_local! {
    static STATEMENTS: Cell<u64> = const { Cell::new(0) };
}

static COUNTING: Once = Once::new();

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
        STATEMENTS.set(STATEMENTS.get() + 1);
    }

    fn enter(&self, _: &span::Id) {}

    fn exit(&self, _: &span::Id) {}
}

async fn page_with_live_kinds(db: &PgPool) -> TestResult {
    let kinds = json!([
        {"kind": "note", "actions": ["share", "read", "write"], "to_see": "read",
            "live": {"read": "read", "write": "write"}},
        {"kind": "list", "actions": ["share"], "to_see": "share", "live": "guarded"}
    ]);
    sqlx::query(
        "UPDATE plugin_component_artifacts
         SET manifest_json = jsonb_set(manifest_json, '{resources}', $2) WHERE plugin_id = $1",
    )
    .bind(PLUGIN)
    .bind(kinds)
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO plugin_component_pages
             (plugin_id, digest, manifest_json, bundle, bundle_digest)
         SELECT plugin_id, digest, '{}', '', $2
         FROM plugin_component_artifacts WHERE plugin_id = $1",
    )
    .bind(PLUGIN)
    .bind(DIGEST)
    .execute(db)
    .await?;
    Ok(())
}

async fn notes_and_lists(db: &PgPool, group: i64, count: i32) -> TestResult {
    sqlx::query(
        "INSERT INTO plugin_resources
             (tenant, plugin_id, kind, resource_id, shared, created_at)
         SELECT 'main', $1, kind, n::text, true, 0
         FROM generate_series(0, $2) AS n, unnest(ARRAY['note', 'list']) AS kind",
    )
    .bind(PLUGIN)
    .bind(count)
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO plugin_resource_shares
             (tenant, plugin_id, kind, resource_id, group_id, actions, created_at)
         SELECT tenant, plugin_id, kind, resource_id, $1, ARRAY['share', 'read', 'write'], 0
         FROM plugin_resources",
    )
    .bind(group)
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO plugin_live_guards (tenant, plugin_id, kind, resource_id, needs)
         SELECT tenant, plugin_id, 'list', resource_id, jsonb_build_object(
             'read', jsonb_build_array(jsonb_build_array(jsonb_build_object(
                 'kind', 'note', 'id', resource_id, 'action', 'read'))),
             'write', jsonb_build_array(jsonb_build_array(jsonb_build_object(
                 'kind', 'note', 'id', resource_id, 'action', 'write'))))
         FROM plugin_resources WHERE kind = 'list'",
    )
    .execute(db)
    .await?;
    Ok(())
}

async fn files(stage: &Stage, group: i64, count: i32) -> TestResult<i64> {
    let cloud = &stage.world.cloud;
    let root = cloud.files.root(stage.user).await?.node.id;
    let folder = cloud.files.create_dir(stage.user, root, "shared").await?;
    let folder = folder.node.id;
    let terms = ShareTerms {
        permissions: Permissions::EDITOR,
        expires_at: None,
        password: PasswordChange::Keep,
    };
    let with = NewGrantee::Group(group);
    cloud.shares.create(stage.user, folder, with, terms).await?;
    let first: Vec<i64> = sqlx::query_scalar(
        "INSERT INTO nodes
             (owner_id, parent_id, name, is_dir, mime, blob, etag, mtime, created_at)
         SELECT $1, $2, 'f' || n, false, 'text/plain', repeat('a', 64), fresh_etag(), 0, 0
         FROM generate_series(0, $3) AS n RETURNING id",
    )
    .bind(stage.user)
    .bind(folder)
    .bind(count)
    .fetch_all(&stage.world.db)
    .await?;
    sqlx::query(
        "INSERT INTO plugin_file_grants
             (tenant, plugin_id, node_id, person_id, can_write, given_at)
         SELECT 'main', $1, id, $2, true, 0 FROM unnest($3::bigint[]) AS id",
    )
    .bind(PLUGIN)
    .bind(stage.user)
    .bind(&first)
    .execute(&stage.world.db)
    .await?;
    first.first().copied().ok_or_else(|| "no file".into())
}

async fn held(db: PgPool, count: i32) -> TestResult<(Capabilities, Vec<HeldStream>)> {
    let stage = staged(db.clone()).await?;
    page_with_live_kinds(&db).await?;
    let group = stage.world.cloud.groups.create("everyone").await?.id;
    let people = fill_people(&db, count * 2, group).await?;
    notes_and_lists(&db, group, count).await?;
    let first = files(&stage, group, count).await?;
    analyze(&db).await?;
    let members = people.into_iter().filter(|person| person % 2 == 0);
    let rooms = members.enumerate().map(|(place, user)| {
        let (kind, id) = match place % 3 {
            0 => ("note", place.to_string()),
            1 => ("list", place.to_string()),
            _ => (
                "file",
                (first + i64::try_from(place).unwrap_or(0)).to_string(),
            ),
        };
        let room = HeldRoom {
            kind: kind.to_owned(),
            id,
        };
        (user, room)
    });
    let sessions = stage.world.cloud.identity.sessions.clone();
    let mut streams = Vec::new();
    for (user, room) in rooms {
        let new = NewLoginSession {
            user_id: user,
            method: "password".to_owned(),
            ip: String::new(),
            user_agent: String::new(),
            sso: None,
        };
        streams.push(HeldStream {
            scope: SCOPE.to_owned(),
            tenant: "main".to_owned(),
            plugin: PLUGIN.to_owned(),
            user,
            session: SessionKey::of(&sessions.create(new).await?),
            origin: Origin {
                fixed_zone: Some("vpn".to_owned()),
                ..Origin::default()
            },
            rooms: vec![room],
        });
    }
    Ok((Capabilities::new(db), streams))
}

async fn statements(capabilities: &Capabilities, streams: &[HeldStream]) -> TestResult<u64> {
    COUNTING.call_once(|| {
        let _already = tracing::subscriber::set_global_default(CountStatements);
    });
    let before = STATEMENTS.get();
    let standing = capabilities.streams_standing(streams).await?;
    let is_open = |found: &Option<Vec<Option<_>>>| {
        let rooms = found.as_deref().unwrap_or_default();
        !rooms.is_empty() && rooms.iter().all(Option::is_some)
    };
    assert!(standing.iter().all(is_open), "a room is closed");
    Ok(STATEMENTS.get() - before)
}

#[sqlx::test]
async fn a_hundred_rooms_cost_as_many_statements_as_three(db: PgPool) -> TestResult {
    let (capabilities, rooms) = held(db, 100).await?;

    let few = statements(&capabilities, &rooms[..3]).await?;
    let many = statements(&capabilities, &rooms).await?;

    assert!(few > 0, "statements are not counted");
    assert_eq!(few, many);
    Ok(())
}

#[sqlx::test]
#[ignore = "a measurement"]
async fn measure_many_rooms(db: PgPool) -> TestResult {
    let (capabilities, rooms) = held(db, 8_000).await?;
    for count in [1, 3, 100, 1_000, 8_000] {
        let asked = &rooms[..count];
        let statements = statements(&capabilities, asked).await?;
        let mut took = Vec::with_capacity(ROUNDS);
        for _ in 0..ROUNDS {
            let started = Instant::now();
            capabilities.streams_standing(asked).await?;
            took.push(started.elapsed());
        }
        took.sort();
        println!(
            "{count} rooms: {statements} statements, median {:?}, slowest {:?}",
            took[ROUNDS / 2],
            took[ROUNDS - 1]
        );
    }
    Ok(())
}

async fn a_round(
    capabilities: &Capabilities,
    parts: &[Vec<HeldStream>],
) -> TestResult<(Duration, Duration)> {
    let turns = Arc::new(Semaphore::new(QUESTIONS_AT_ONCE));
    let begun = Instant::now();
    let asked = parts.iter().map(|part| {
        let (capabilities, turns) = (capabilities.clone(), Arc::clone(&turns));
        let part = part.clone();
        tokio::spawn(async move {
            let _turn = turns.acquire().await;
            let since = Instant::now();
            let found = capabilities.streams_standing(&part).await;
            found.map(|_| (since.elapsed(), begun.elapsed()))
        })
    });
    let (mut longest, mut last) = (Duration::ZERO, Duration::ZERO);
    for one in asked.collect::<Vec<_>>() {
        let (alone, with_waiting) = one.await??;
        longest = longest.max(alone);
        last = last.max(with_waiting);
    }
    Ok((longest, last))
}

const ROOMS_OF_A_PAGE: usize = 8;
const PAGES_OF_A_PART: usize = 100;

fn as_a_server_asks(singles: &[HeldStream]) -> Vec<Vec<HeldStream>> {
    let pages: Vec<HeldStream> = singles
        .chunks(ROOMS_OF_A_PAGE)
        .map(|chunk| HeldStream {
            rooms: chunk.iter().flat_map(|one| one.rooms.clone()).collect(),
            ..chunk[0].clone()
        })
        .collect();
    let parts = pages.chunks(PAGES_OF_A_PART);
    parts.map(<[HeldStream]>::to_vec).collect()
}

#[sqlx::test]
#[ignore = "a measurement"]
async fn measure_a_full_server_in_parts(db: PgPool) -> TestResult {
    let (capabilities, singles) = held(db, 8_000).await?;
    let parts = as_a_server_asks(&singles);
    for part in &parts {
        statements(&capabilities, part).await?;
    }
    let mut rounds = Vec::with_capacity(ROUNDS);
    for _ in 0..ROUNDS {
        rounds.push(a_round(&capabilities, &parts).await?);
    }
    rounds.sort_by_key(|(_, last)| *last);
    let slowest_question = rounds.iter().map(|(longest, _)| *longest).max();
    println!(
        "8000 rooms of 1000 pages in {} parts: round median {:?}, slowest {:?}, longest question {:?}",
        parts.len(),
        rounds[ROUNDS / 2].1,
        rounds[ROUNDS - 1].1,
        slowest_question.unwrap_or_default(),
    );
    Ok(())
}
