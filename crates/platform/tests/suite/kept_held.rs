use acloud_core::iam::By;
use acloud_core::testing::aging::somebody_waits_for_a_row;
use acloud_core::testing::plugin_fill::leave_many;
use acloud_core::testing::plugin_store as store;
use acloud_core::users::deletion::Fate;
use acloud_platform::{Delivery, Work, clear_farewells};

use crate::farewells::Leaving;
use crate::harness::{NOTES, SCOPE};
use crate::kept::about;
use crate::work::{claimed, now};

const MANY: i64 = 1000;
const HOUR: i64 = 3600 * 1_000_000;
const FULL: &str = "err:limit:administrators have to decide about 1000 things of this app first";
const A_DAY_LATER: &str = "UPDATE plugin_resources_left SET told_again_at = told_again_at - 86400";
const A_WEEK_LATER: &str = "UPDATE plugin_resources_left SET held_at = held_at - 7 * 86400";
const MADE_ROOM: &str = "DELETE FROM plugin_resources WHERE resource_id LIKE 'many-%'";
const HELD: &str = "UPDATE plugin_resources_left
    SET held_at = 1, told_again_at = extract(epoch FROM clock_timestamp())::bigint";
const NO_LONGER_HELD: &str = "UPDATE plugin_resources_left SET held_at = NULL";
const LOCK: &str = "SELECT 1 FROM plugin_resources WHERE number = $1 FOR UPDATE";
const WORK_BEFORE: &str = "SELECT count(*) FROM plugin_work
    WHERE job_key = $1::text AND name LIKE 'thing.%' AND failed_at IS NULL";
const TAKE_BACK: &str = "UPDATE plugin_resources_kept
    SET decided = NULL, to_person = NULL, decided_at = NULL WHERE number = $1";

impl Leaving {
    async fn full(&self) {
        let env = &self.env;
        leave_many(&env.cloud.db, NOTES, MANY).await.unwrap();
        let second: &[&str] = &["register", "page", "second"];
        assert_eq!(env.run(NOTES, env.bob, SCOPE, &[second]).await, ["ok:"]);
        self.remove(Fate::Keep).await;
        let work = &env.capabilities.work;
        let mut at = now();
        for _ in 0..10 {
            for one in claimed(env, at).await {
                match self.is_refused(&one).await {
                    true => work.failed(&one, "the list is full", at).await.unwrap(),
                    false => work.done(&one).await.unwrap(),
                }
            }
            at += HOUR;
        }
        self.cleared().await;
        self.cleared().await;
    }

    async fn never_answers(&self) {
        let mut at = now();
        for _ in 0..10 {
            for one in claimed(&self.env, at).await {
                let work = &self.env.capabilities.work;
                work.failed(&one, "not now", at).await.unwrap();
            }
            at += HOUR;
        }
    }

    async fn is_refused(&self, one: &Delivery) -> bool {
        let Work::Event { id, .. } = &one.work else {
            return false;
        };
        if one.plugin != NOTES {
            return false;
        }
        let step = ["leave", id, "page", "own", "bob@example.org", "1"];
        assert_eq!(self.notes(&step).await, FULL);
        true
    }

    async fn hears_nothing(&self) -> bool {
        let found = claimed(&self.env, now()).await;
        !found.iter().any(|one| one.name == "person.removed")
    }

    async fn shows(&self, id: &str) -> bool {
        self.unmanaged().await.iter().any(|one| one == id)
    }

    async fn room(&self, id: &str) {
        self.delete(id, self.env.ada).await.unwrap();
        let (delivery, deleted) = self.heard(now()).await.unwrap();
        assert_eq!(self.notes(&["settled", &deleted]).await, "ok:");
        self.done(&[delivery]).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_list_holds_everything_of_that_person_and_tells_all_of_it_again() {
    let world = Leaving::new().await;

    world.full().await;

    assert!(world.exists("own").await);
    assert!(world.exists("second").await, "the app never came to it");
    assert!(world.hears_nothing().await);
    for id in ["many-1", "many-2"] {
        world.room(id).await;
    }
    world.cleared().await;
    let event = world.event().await;
    let listed = world.notes(&["things", &event, "", "10"]).await;
    assert!(listed.contains("page own owned []"), "{listed}");
    assert!(listed.contains("page second owned []"), "{listed}");
    for id in ["own", "second"] {
        let step = ["leave", &event, "page", id, "bob@example.org", "1"];
        assert_eq!(world.notes(&step).await, "ok:");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_app_fails_at_is_told_again_once_a_day() {
    let world = Leaving::new().await;
    world.full().await;
    world.room("many-1").await;
    world.cleared().await;
    let first = world.event().await;
    world.never_answers().await;

    world.cleared().await;
    assert!(world.hears_nothing().await);
    assert!(world.exists("own").await);

    let aged = sqlx::query(A_DAY_LATER).execute(&world.env.cloud.db).await;
    aged.unwrap();
    world.cleared().await;
    assert_ne!(world.event().await, first);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_decision_taken_back_in_that_instant_is_not_told_again() {
    let world = Leaving::new().await;
    let cloud = &world.env.cloud;
    world.left().await;
    world.delete("own", world.env.ada).await.unwrap();
    world.given_up().await;
    let number = store::resource_number(&cloud.db, SCOPE, NOTES, "own").await;
    let number = number.unwrap();
    let mut other = cloud.db.begin().await.unwrap();
    for change in [LOCK, TAKE_BACK] {
        let change = sqlx::query(change).bind(number).execute(&mut *other);
        change.await.unwrap();
    }
    let base = cloud.base.clone();
    let clearing = tokio::spawn(async move { clear_farewells(&base).await });
    while !somebody_waits_for_a_row(&cloud.db).await.unwrap() {
        tokio::task::yield_now().await;
    }

    other.commit().await.unwrap();
    clearing.await.unwrap().unwrap();

    let queued: i64 = sqlx::query_scalar(WORK_BEFORE)
        .bind(number)
        .fetch_one(&cloud.db)
        .await
        .unwrap();
    assert_eq!(queued, 0, "the app would delete what nobody decided");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_row_says_when_the_app_may_already_have_carried_it_out() {
    let world = Leaving::new().await;
    world.left().await;
    world.delete("own", world.env.ada).await.unwrap();
    let may_be_done = async || world.one("own").await.left.unwrap().may_be_done;
    assert!(!may_be_done().await, "the app has not heard it");

    world.given_up().await;
    assert!(may_be_done().await);
    world.cleared().await;
    assert!(may_be_done().await, "told anew, but it was told before");

    world.take_back("own", world.env.ada).await.unwrap();
    assert!(!may_be_done().await);
    world.delete("own", world.env.ada).await.unwrap();
    assert!(!may_be_done().await, "this decision is a new one");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_app_passes_over_once_there_is_room_waits_no_longer() {
    let world = Leaving::new().await;
    world.full().await;
    let made = sqlx::query(MADE_ROOM).execute(&world.env.cloud.db).await;
    made.unwrap();
    world.cleared().await;
    let (told, event) = world.told().await;
    let step = ["leave", &event, "page", "own", "bob@example.org", "1"];
    assert_eq!(world.notes(&step).await, "ok:");
    world.done(&told).await;

    world.cleared().await;

    assert!(world.one("own").await.left.is_some());
    let lent = world.one("lent").await;
    assert!(lent.left.is_none() && !lent.is_unanswered);
    world.give("lent", world.dave).await.unwrap();
    assert!(world.holds(world.dave, "lent", "share").await);
    let aged = sqlx::query(A_DAY_LATER).execute(&world.env.cloud.db).await;
    aged.unwrap();
    world.cleared().await;
    assert!(world.hears_nothing().await, "nothing is asked for again");
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_week_without_an_answer_administrators_decide() {
    let world = Leaving::new().await;
    world.full().await;
    for id in ["own", "second", "lent"] {
        assert!(!world.shows(id).await, "{id} waits for the app");
    }
    let (ada, dave) = (world.env.ada, world.dave);
    assert!(world.delete("own", ada).await.is_err());

    let aged = sqlx::query(A_WEEK_LATER).execute(&world.env.cloud.db).await;
    aged.unwrap();
    world.cleared().await;

    for id in ["own", "second", "lent"] {
        assert!(world.exists(id).await && world.shows(id).await, "{id}");
    }
    assert!(world.delete("lent", ada).await.is_err(), "others have it");
    world.give("lent", dave).await.unwrap();
    assert!(world.holds(dave, "lent", "share").await);
    world.delete("own", ada).await.unwrap();
    let (delivery, deleted) = world.heard(now()).await.unwrap();
    assert_eq!(about(&delivery), "notes platform thing.deleted page own");
    assert_eq!(world.notes(&["settled", &deleted]).await, "ok:");
    assert!(!world.exists("own").await);
    world.give("second", dave).await.unwrap();
    assert!(world.holds(dave, "second", "delete").await);
    world.take_back("second", ada).await.unwrap();
    world.cleared().await;
    assert!(world.exists("second").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_that_waits_is_not_handed_on_either() {
    let world = Leaving::new().await;
    world.left().await;
    world.give("own", world.dave).await.unwrap();
    let (_, handed) = world.heard(now()).await.unwrap();
    let by = By::System("test");
    let to_carol = Fate::ToUser(world.carol);
    let users = &world.env.cloud.users;
    users.remove(&by, world.dave, to_carol, 30).await.unwrap();
    let (told, _) = world.told().await;
    world.done(&told).await;
    assert_eq!(world.notes(&["settled", &handed]).await, "ok:");
    let set = async |change: &'static str| {
        let changed = sqlx::query(change).execute(&world.env.cloud.db).await;
        changed.unwrap();
        world.cleared().await;
    };

    set(HELD).await;
    assert!(!world.holds(world.carol, "own", "read").await);
    assert!(world.exists("own").await);

    set(NO_LONGER_HELD).await;
    assert!(world.holds(world.carol, "own", "read").await);
}
