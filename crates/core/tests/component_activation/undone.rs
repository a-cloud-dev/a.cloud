use acloud_apps::management::{Ending, Owned, end};
use acloud_apps::registry_token::{set_token, token_marks};
use acloud_apps::{
    Brought, ComponentError, GivenUp, PluginRegistry, Trust, Unfinished, begin_run, bring_in,
    end_run, give_up_runs, give_up_set, registries, running_sets, trust, trusted, undo_run,
    unfinished,
};
use acloud_core::iam::By;
use acloud_core::testing::committed;
use serde_json::json;
use sqlx::PgPool;

use crate::managed::{by_key, started};
use crate::samples::source;
use crate::support::{TestResult, World};

const DEAD: &str = "server-dead";
pub const SOMEBODY_WAITS: &str = "SELECT EXISTS (SELECT 1 FROM pg_stat_activity
    WHERE datname = current_database() AND wait_event_type = 'Lock')";

async fn begun(world: &World, by: &By<'_>, server: &str) -> TestResult<i64> {
    let (sources, trusted) = ([source()], [source().id]);
    let at = ("terraform-prod", "office", server);
    let run = committed(&world.cloud, async |tx| {
        let brought = bring_in(tx, (&sources, &trusted), by).await?;
        begin_run(tx, at, &brought, by).await
    });
    Ok(run.await?)
}

fn elsewhere() -> PluginRegistry {
    PluginRegistry {
        url: "https://elsewhere.example/index.json".to_owned(),
        ..source()
    }
}

async fn moved_away(world: &World, by: &By<'_>) -> TestResult<i64> {
    let run = committed(&world.cloud, async |tx| {
        let brought = bring_in(tx, (&[elsewhere()], &[]), by).await?;
        begin_run(tx, ("terraform-prod", "office", DEAD), &brought, by).await
    });
    Ok(run.await?)
}

async fn standing(world: &World) -> TestResult<(bool, bool)> {
    let mut c = world.cloud.connection().await?;
    let known = registries::list(&mut c).await?;
    let is_there = known.iter().any(|one| one.id == source().id);
    let key = source().public_key_ed25519.trim().to_ascii_lowercase();
    Ok((is_there, trusted(&mut c).await?.contains(&key)))
}

async fn undone(world: &World, run: i64) -> Result<Vec<String>, ComponentError> {
    committed(&world.cloud, async |tx| {
        undo_run(tx, run, &By::System("test")).await
    })
    .await
}

#[sqlx::test]
async fn a_failed_run_is_undone_once_and_only_by_its_own_attempt(db: PgPool) -> TestResult {
    let (world, _, _, first) = started(db).await?;
    let by = by_key(&world, &first);
    let run = begun(&world, &by, DEAD).await?;
    assert_eq!(standing(&world).await?, (true, true));

    let gone = [DEAD.to_owned()];
    let system = By::System("test");
    assert_eq!(
        cleanly(give_up_runs(&world.cloud.base, &[], &system).await?),
        0
    );
    assert_eq!(
        cleanly(give_up_runs(&world.cloud.base, &gone, &system).await?),
        1
    );
    assert_eq!(standing(&world).await?, (false, false));

    let late = committed(&world.cloud, async |tx| end_run(tx, run, &by).await).await;
    assert!(matches!(late, Err(ComponentError::RunGivenUp)), "{late:?}");
    assert_eq!(undone(&world, run).await?, Vec::<String>::new());
    let next = begun(&world, &by, DEAD).await?;
    assert_ne!(next, run);
    assert_eq!(undone(&world, run).await?, Vec::<String>::new());
    assert_eq!(standing(&world).await?, (true, true));
    assert_eq!(undone(&world, next).await?, Vec::<String>::new());
    assert_eq!(standing(&world).await?, (false, false));
    Ok(())
}

fn cleanly(given_up: GivenUp) -> usize {
    assert!(given_up.failed.is_empty(), "{given_up:?}");
    given_up.undone
}

#[sqlx::test]
async fn a_run_that_cannot_be_undone_stops_no_other(db: PgPool) -> TestResult {
    let (world, _, _, first) = started(db.clone()).await?;
    let by = by_key(&world, &first);
    let broken = committed(&world.cloud, async |tx| {
        let at = ("terraform-prod", "broken", DEAD);
        begin_run(tx, at, &Brought::default(), &by).await
    })
    .await?;
    sqlx::query("UPDATE plugin_set_runs SET brought = '{\"sources\": []}' WHERE attempt = $1")
        .bind(broken)
        .execute(&db)
        .await?;
    begun(&world, &by, DEAD).await?;

    let gone = [DEAD.to_owned()];
    let given_up = give_up_runs(&world.cloud.base, &gone, &By::System("test")).await?;

    assert_eq!(given_up.undone, 1);
    let failed: Vec<i64> = given_up.failed.iter().map(|(run, _)| *run).collect();
    assert_eq!(failed, [broken]);
    assert_eq!(standing(&world).await?, (false, false));
    Ok(())
}

#[sqlx::test]
async fn a_server_that_wakes_late_tells_what_was_really_left(db: PgPool) -> TestResult {
    let (world, _, _, first) = started(db.clone()).await?;
    let run = begun(&world, &by_key(&world, &first), DEAD).await?;
    let id = source().id;
    let trusted_since = json!({ "sources": [],
        "trusted": [{ "source": id, "authority": "an earlier key", "generation": 1 }] });
    sqlx::query("UPDATE plugin_set_runs SET brought = $1")
        .bind(trusted_since)
        .execute(&db)
        .await?;

    let gone = [DEAD.to_owned()];
    let system = By::System("test");
    assert_eq!(
        cleanly(give_up_runs(&world.cloud.base, &gone, &system).await?),
        1
    );

    let mut c = world.cloud.connection().await?;
    let told = unfinished(&mut c, ("terraform-prod", "office")).await?;
    let Some(Unfinished::Stopped { stays, .. }) = told else {
        panic!("{told:?}");
    };
    assert_eq!(stays, [id]);
    assert_eq!(undone(&world, run).await?, stays);
    Ok(())
}

#[sqlx::test]
async fn an_administrator_ends_a_set_that_stays_busy(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let by = by_key(&world, &first);
    let run = begun(&world, &by, "server-alive").await?;
    let running = running_sets(&mut *world.cloud.connection().await?).await?;
    let sets: Vec<&str> = running.iter().map(|one| one.set.as_str()).collect();
    assert_eq!(sets, ["office"]);

    let at = ("terraform-prod", "office");
    committed(&world.cloud, async |tx| {
        give_up_set(tx, at, &world.cloud.by(root)).await
    })
    .await?;

    let mut c = world.cloud.connection().await?;
    assert_eq!(running_sets(&mut c).await?, []);
    assert_eq!(standing(&world).await?, (false, false));
    let late = committed(&world.cloud, async |tx| end_run(tx, run, &by).await).await;
    assert!(matches!(late, Err(ComponentError::RunGivenUp)), "{late:?}");
    begun(&world, &by, "server-alive").await?;
    Ok(())
}

#[sqlx::test]
async fn what_a_person_decided_meanwhile_is_not_undone(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let (by, anna) = (by_key(&world, &first), world.cloud.by(root));
    let run = begun(&world, &by, DEAD).await?;
    let id = source().id;
    committed(&world.cloud, async |tx| {
        end(tx, Ending::One(Owned::Source(&id)), &anna).await
    })
    .await?;
    committed(&world.cloud, async |tx| {
        trust(tx, Trust::Registry(&id), true, &anna).await
    })
    .await?;

    assert_eq!(undone(&world, run).await?, Vec::<String>::new());

    assert_eq!(standing(&world).await?, (true, true));
    Ok(())
}

#[sqlx::test]
async fn an_address_that_is_taken_back_leaves_no_token_of_the_other_place(
    db: PgPool,
) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let (by, anna) = (by_key(&world, &first), world.cloud.by(root));
    let run = begun(&world, &by, DEAD).await?;
    committed(&world.cloud, async |tx| end_run(tx, run, &by).await).await?;
    let run = moved_away(&world, &by).await?;
    let at = (source().id, elsewhere().url);
    let at = (at.0.as_str(), at.1.as_str());
    committed(&world.cloud, async |tx| {
        set_token(tx, at, "sealed", &anna).await
    })
    .await?;

    undone(&world, run).await?;

    let mut c = world.cloud.connection().await?;
    let known = registries::list(&mut c).await?;
    assert!(known.iter().any(|one| one.url == source().url));
    assert!(token_marks(&mut c).await?.is_empty());
    Ok(())
}

#[sqlx::test]
async fn an_address_that_is_taken_back_is_silent_only_from_then_on(db: PgPool) -> TestResult {
    let (world, _, _, first) = started(db.clone()).await?;
    let by = by_key(&world, &first);
    let run = begun(&world, &by, DEAD).await?;
    committed(&world.cloud, async |tx| end_run(tx, run, &by).await).await?;
    let run = moved_away(&world, &by).await?;
    sqlx::query("UPDATE plugin_registries SET placed_at = 0, silence_told_at = 1")
        .execute(&db)
        .await?;

    undone(&world, run).await?;

    let (is_placed_now, was_told): (bool, bool) = sqlx::query_as(
        "SELECT placed_at >= extract(epoch FROM now())::bigint - 600, silence_told_at IS NOT NULL
         FROM plugin_registries WHERE id = 'source'",
    )
    .fetch_one(&db)
    .await?;
    assert_eq!((is_placed_now, was_told), (true, false));
    Ok(())
}

#[sqlx::test]
async fn whoever_brings_a_source_waits_for_the_apps_before_it_holds_the_source(
    db: PgPool,
) -> TestResult {
    let (world, _, _, first) = started(db.clone()).await?;
    let by = by_key(&world, &first);
    let run = begun(&world, &by, DEAD).await?;
    committed(&world.cloud, async |tx| end_run(tx, run, &by).await).await?;
    let mut apps = db.begin().await?;
    sqlx::query("SELECT scope FROM plugin_component_scopes FOR UPDATE")
        .fetch_all(&mut *apps)
        .await?;

    let looking = async {
        while !sqlx::query_scalar::<_, bool>(SOMEBODY_WAITS)
            .fetch_one(&db)
            .await?
        {
            tokio::task::yield_now().await;
        }
        let source = "SELECT id FROM plugin_registries WHERE id = 'source' FOR UPDATE NOWAIT";
        let free = sqlx::query(source).fetch_one(&db).await.is_ok();
        apps.commit().await?;
        Ok::<bool, sqlx::Error>(free)
    };
    let (moved, is_free) = tokio::join!(moved_away(&world, &by), looking);

    moved?;
    assert!(is_free?);
    Ok(())
}
