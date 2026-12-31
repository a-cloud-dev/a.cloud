use acloud_base::Error;
use acloud_core::iam::Principal;
use acloud_core::testing::plugin_store as store;
use acloud_core::users::deletion::Fate;
use acloud_platform::clear_farewells;

use crate::farewells::Leaving;
use crate::harness::{NOTES, SCOPE};
use crate::search::index;
use crate::switching::turn;

const HOLD: &str = "SELECT id FROM users WHERE id = $1 FOR UPDATE";
const GIVEN: &str = "SELECT resource_id FROM plugin_resources WHERE owner_id = $1
    UNION SELECT resource_id FROM plugin_resource_shares WHERE user_id = $1 ORDER BY 1";
const OWN_PID: &str = "SELECT pg_backend_pid()";
const CANCEL_WHO_WAITS_FOR: &str = "SELECT coalesce(bool_or(pg_cancel_backend(pid)), false)
    FROM pg_stat_activity WHERE $1 = ANY (pg_blocking_pids(pid))";

impl Leaving {
    async fn as_carol(&self, steps: &[&[&str]]) {
        let made = self.env.run(NOTES, self.carol, SCOPE, steps).await;
        assert!(made.iter().all(|line| line.starts_with("ok:")), "{made:?}");
    }

    async fn cleared_while_the_database_fails(&self) -> bool {
        let cloud = &self.env.cloud;
        let mut other = cloud.db.begin().await.unwrap();
        sqlx::query(HOLD)
            .bind(self.dave)
            .execute(&mut *other)
            .await
            .unwrap();
        let holder: i32 = sqlx::query_scalar(OWN_PID)
            .fetch_one(&mut *other)
            .await
            .unwrap();
        let base = cloud.base.clone();
        let clearing = tokio::spawn(async move { clear_farewells(&base).await.is_ok() });
        let mut is_cancelled = false;
        while !is_cancelled {
            is_cancelled = sqlx::query_scalar(CANCEL_WHO_WAITS_FOR)
                .bind(holder)
                .fetch_one(&cloud.db)
                .await
                .unwrap();
        }
        let outcome = clearing.await.unwrap();
        other.rollback().await.unwrap();
        outcome
    }

    async fn takes_over(&self, id: &str) -> Result<(), Error> {
        let cloud = &self.env.cloud;
        let number = store::resource_number(&cloud.db, SCOPE, NOTES, id)
            .await
            .unwrap();
        let to = Principal::User(self.dave);
        let by = cloud.by(self.env.ada);
        cloud.app_rights.name_plugin_manager(&by, number, to).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_of_somebody_who_is_still_there_is_never_among_those_of_the_person_who_is_gone() {
    let world = Leaving::new().await;
    let bob = world.env.bob.to_string();
    world
        .as_carol(&[
            &["register", "page", "hers"],
            &["grant", "page", "hers", &bob, "share,read"],
        ])
        .await;
    world.remove(Fate::ToUser(world.dave)).await;
    let event = world.event().await;
    let dave = world.dave.to_string();

    let things = world.notes(&["things", &event, "", "10"]).await;
    let given = world
        .notes(&["hand-over", &event, "page", "hers", &dave])
        .await;
    let gone = world.notes(&["let-go", &event, "page", "hers"]).await;
    world.all_done().await;
    world.cleared().await;

    assert!(!things.contains("hers"), "{things}");
    assert!(!things.contains("led"), "ada manages it: {things}");
    assert_eq!([given, gone], ["err:not-found:"; 2]);
    assert!(world.holds(world.carol, "hers", "delete").await);
    assert!(!world.holds(world.dave, "hers", "read").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_neither_takes_a_thing_from_others_nor_gives_it_to_a_mere_reader() {
    let world = Leaving::new().await;
    let (env, carol, dave) = (&world.env, world.carol, world.dave.to_string());
    let made = env
        .run(
            NOTES,
            env.bob,
            SCOPE,
            &[&["grant", "page", "lent", &dave, "share,read"]],
        )
        .await;
    assert!(made[0].starts_with("ok:"), "{made:?}");
    world.remove(Fate::Keep).await;
    let event = world.event().await;
    let reader = carol.to_string();

    let taken = world.notes(&["let-go", &event, "page", "lent"]).await;
    let to_reader = ["hand-over", &event, "page", "lent", &reader];
    assert_eq!(world.notes(&to_reader).await, "err:denied:");
    let to_sharer = ["hand-over", &event, "page", "lent", &dave];
    assert_eq!(world.notes(&to_sharer).await, "ok:");

    assert_eq!(taken, "err:conflict:others still have it");
    assert!(world.holds(world.dave, "lent", "delete").await);
    assert!(world.holds(carol, "lent", "read").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn no_search_entry_keeps_the_text_of_a_thing_that_is_removed() {
    let world = Leaving::new().await;
    let env = &world.env;
    let steps: &[&[&str]] = &[
        &["index", "only", "own", "harbour"],
        &["index", "both", "own+lent", "harbour"],
        &["index", "neither", "own+alone", "harbour"],
        &["index", "others", "lent", "harbour"],
    ];
    assert_eq!(env.run(NOTES, env.bob, SCOPE, steps).await, ["ok:"; 4]);
    index(env).await;
    world.remove(Fate::Keep).await;
    world.all_done().await;

    world.cleared().await;

    let kept = store::entries(&env.cloud.db, NOTES).await.unwrap();
    assert_eq!(kept, ["others"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_fails_for_a_moment_is_given_the_next_time() {
    let world = Leaving::new().await;
    world.remove(Fate::ToUser(world.dave)).await;
    world.all_done().await;
    turn(&world.env.cloud, NOTES, false).await.unwrap();

    assert!(!world.cleared_while_the_database_fails().await);
    assert_eq!(world.cleared().await, 0, "an app that is off only waits");
    turn(&world.env.cloud, NOTES, true).await.unwrap();
    world.cleared().await;

    let given: Vec<String> = sqlx::query_scalar(GIVEN)
        .bind(world.dave)
        .fetch_all(&world.env.cloud.db)
        .await
        .unwrap();
    assert_eq!(given, ["lent", "team"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_administrator_takes_only_what_the_list_shows() {
    let world = Leaving::new().await;
    world.remove(Fate::Keep).await;

    for id in ["own", "lent", "alone", "team", "led"] {
        assert!(world.takes_over(id).await.is_err(), "{id} still waits");
    }
    store::forget_who_left(&world.env.cloud.db).await.unwrap();
    assert!(world.takes_over("own").await.is_err(), "it is private");
    assert!(world.takes_over("led").await.is_err(), "ada manages it");

    for id in world.unmanaged().await {
        world.takes_over(&id).await.unwrap();
        assert!(world.holds(world.dave, &id, "share").await, "{id}");
    }
    assert!(!world.holds(world.dave, "own", "read").await);
}
