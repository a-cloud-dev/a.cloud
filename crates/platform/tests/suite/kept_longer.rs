use std::time::Duration;

use acloud_base::Error;
use acloud_core::iam::By;
use acloud_core::testing::plugin_fill::leave_many;
use acloud_core::testing::plugin_store as store;
use acloud_core::users::deletion::Fate;
use acloud_platform::clear_farewells;
use acloud_rights::resources::Decision;
use acloud_runtime::Identity;

use crate::farewells::{Leaving, RETENTION_DAYS};
use crate::harness::{NOTES, OTHER, SCOPE};
use crate::kept::{about, trail};
use crate::switching::{turn, uninstall};
use crate::work::{claimed, now};

const MANY: i64 = 1000;
const HOUR: i64 = 3600 * 1_000_000;

fn reason(refused: Result<(), Error>) -> String {
    match refused {
        Err(Error::Invalid { reason, .. }) => reason,
        other => panic!("not refused in words: {other:?}"),
    }
}

impl Leaving {
    pub(crate) async fn take_back(&self, id: &str, by: i64) -> Result<(), Error> {
        let cloud = &self.env.cloud;
        let number = store::resource_number(&cloud.db, SCOPE, NOTES, id).await;
        let rights = &cloud.app_rights;
        rights.take_back(&cloud.by(by), number.unwrap()).await
    }

    async fn dave_goes(&self, fate: Fate) {
        let by = By::System("test");
        let users = &self.env.cloud.users;
        let gone = users.remove(&by, self.dave, fate, RETENTION_DAYS).await;
        gone.unwrap();
        if fate == Fate::Keep {
            acloud_core::testing::leaving::erase(users, self.dave)
                .await
                .unwrap();
        } else {
            users.steps().finish(self.dave).await.unwrap();
        }
    }

    pub(crate) async fn given_up(&self) {
        let mut at = now();
        for _ in 0..10 {
            let (delivery, _) = self.heard(at).await.unwrap();
            let work = &self.env.capabilities.work;
            work.failed(&delivery, "not now", at).await.unwrap();
            at += HOUR;
        }
    }

    async fn has(&self, plugin: &str, id: &str) -> bool {
        store::resource_number(&self.env.cloud.db, SCOPE, plugin, id)
            .await
            .is_ok()
    }

    async fn leaves_own(&self, event: &str) -> String {
        self.notes(&["leave", event, "page", "own", "bob@example.org", "1"])
            .await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_whose_new_owner_goes_before_the_app_answers_is_left_again() {
    let world = Leaving::new().await;
    world.left().await;
    world.give("own", world.dave).await.unwrap();
    let (_, handed) = world.heard(now()).await.unwrap();
    world.dave_goes(Fate::Keep).await;

    let (told, gone) = world.told().await;
    let listed = world.notes(&["things", &gone, "", "10"]).await;
    assert_eq!(listed, "ok:page own owned []");
    world.done(&told).await;
    assert_eq!(world.notes(&["settled", &handed]).await, "ok:");
    world.cleared().await;
    world.cleared().await;

    let left = world.one("own").await.left.unwrap();
    assert_eq!(left.name.as_deref(), Some("bob@example.org"));
    assert_eq!((left.size, left.decided), (Some(2048), None));
    world.give("own", world.carol).await.unwrap();
    assert!(world.holds(world.carol, "own", "delete").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_whose_new_owner_goes_belongs_to_whom_their_things_went() {
    let world = Leaving::new().await;
    world.left().await;
    world.give("own", world.dave).await.unwrap();
    let (_, handed) = world.heard(now()).await.unwrap();
    world.dave_goes(Fate::ToUser(world.carol)).await;
    let (told, _) = world.told().await;
    world.done(&told).await;
    assert_eq!(world.notes(&["settled", &handed]).await, "ok:");

    world.cleared().await;

    assert!(world.holds(world.carol, "own", "delete").await);
    let left = world.one("own").await.left.unwrap();
    assert_eq!(left.decided, Some(Decision::Given));
    let (delivery, event) = world.heard(now()).await.unwrap();
    assert_eq!(
        about(&delivery),
        "notes platform thing.handed-over page own"
    );
    let carol = format!("ok:{}", world.carol);
    assert_eq!(world.notes(&["new-owner", &event]).await, carol);
    assert_eq!(world.notes(&["settled", &event]).await, "ok:");
    world.cleared().await;
    assert!(world.holds(world.carol, "own", "delete").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_app_stops_nobodys_clean_up_and_gets_no_decision() {
    let world = Leaving::new().await;
    let env = &world.env;
    let later = ["leave-later", "page", "locked", "Locked", ""];
    assert_eq!(world.notes(&later).await, "ok:");
    let of_other: &[&str] = &["register", "page", "theirs"];
    assert_eq!(env.run(OTHER, env.bob, SCOPE, &[of_other]).await, ["ok:"]);
    world.left().await;
    world.delete("own", env.ada).await.unwrap();
    world.given_up().await;
    turn(&env.cloud, NOTES, false).await.unwrap();
    uninstall(&env.cloud, NOTES).await.unwrap();
    assert!(world.has(OTHER, "theirs").await);

    clear_farewells(&env.cloud.base).await.unwrap();

    assert!(!world.has(OTHER, "theirs").await);
    assert!(world.exists("own").await);
    let given = world.give("locked", world.dave).await;
    for refused in [given, world.delete("locked", env.ada).await] {
        assert_eq!(
            reason(refused),
            "its app is removed, install it again first"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_list_takes_no_more_and_what_a_gone_person_had_waits_for_room() {
    let world = Leaving::new().await;
    let env = &world.env;
    leave_many(&env.cloud.db, NOTES, MANY).await.unwrap();
    let full = "err:limit:administrators have to decide about 1000 things of this app first";
    let new = ["leave-later", "page", "new", "New", ""];
    assert_eq!(world.notes(&new).await, full);
    assert!(!world.exists("new").await);
    let of_other = world.app(OTHER, &new).await;
    assert_eq!(of_other, "ok:", "each app has its own list");
    let renamed = ["leave-later", "page", "many-1", "Renamed", ""];
    assert_eq!(world.notes(&renamed).await, "ok:");
    world.remove(Fate::Keep).await;
    let (told, event) = world.told().await;
    assert_eq!(world.leaves_own(&event).await, full);
    world.done(&told).await;

    world.cleared().await;
    assert!(world.exists("own").await, "nothing is lost");
    assert!(claimed(env, now()).await.is_empty(), "the list is full");
    world.delete("many-1", env.ada).await.unwrap();
    let (_, deleted) = world.heard(now()).await.unwrap();
    assert_eq!(world.notes(&["settled", &deleted]).await, "ok:");
    world.cleared().await;

    let again = world.event().await;
    assert_ne!(again, event);
    assert_eq!(
        world.notes(&["things", &again, "", "1"]).await,
        "ok:page own owned [] more"
    );
    assert_eq!(world.leaves_own(&again).await, "ok:");
    world.cleared().await;
    assert!(world.exists("own").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_first_leave_is_in_the_audit_log() {
    let world = Leaving::new().await;
    for name in ["One", "Two", "Three"] {
        let step = ["leave-later", "page", "locked", name, ""];
        assert_eq!(world.notes(&step).await, "ok:");
    }

    assert_eq!(trail(&world, "component.leave").await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_of_an_app_leaves_nothing_to_administrators() {
    let world = Leaving::new().await;
    let step: &[&str] = &["leave-later", "page", "locked", "Locked", ""];
    let mut call = world.env.invocation(NOTES, world.env.ada, SCOPE, &[step]);
    call.caller.identity = Identity::Service(NOTES.into());
    call.caller.is_guest = true;

    let said = world.env.call(call, Duration::from_secs(20)).await.unwrap();

    assert_eq!(said, ["err:denied:"]);
    assert!(!world.exists("locked").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_chosen_person_is_about_to_get_is_not_left() {
    let world = Leaving::new().await;
    world.remove(Fate::ToUser(world.dave)).await;

    let step = ["leave-later", "page", "own", "Own", ""];
    let refused = world.notes(&step).await;

    assert_eq!(refused, "err:conflict:somebody was chosen to get it");
    let event = world.event().await;
    let dave = world.dave.to_string();
    let step = ["hand-over", &event, "page", "own", &dave];
    assert_eq!(world.notes(&step).await, "ok:");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_decision_is_taken_back_until_the_app_answers() {
    let world = Leaving::new().await;
    let env = &world.env;
    world.left().await;
    world.delete("own", env.ada).await.unwrap();
    let by_carol = world.take_back("own", world.carol).await;
    assert!(matches!(by_carol, Err(Error::Forbidden)));

    world.take_back("own", env.ada).await.unwrap();

    assert!(world.heard(now()).await.is_none(), "the app hears nothing");
    let left = world.one("own").await.left.unwrap();
    assert_eq!((left.size, left.decided), (Some(2048), None));
    assert_eq!(trail(&world, "iam.plugin_resource.take_back").await, 1);
    assert_eq!(
        reason(world.take_back("own", env.ada).await),
        "nothing is decided yet"
    );
    world.give("own", world.dave).await.unwrap();
    world.take_back("own", env.ada).await.unwrap();
    assert!(!world.holds(world.dave, "own", "read").await);
    world.give("own", world.carol).await.unwrap();
    let (delivery, event) = world.heard(now()).await.unwrap();
    let carol = format!("ok:{}", world.carol);
    assert_eq!(world.notes(&["new-owner", &event]).await, carol);
    assert_eq!(
        reason(world.take_back("own", env.ada).await),
        "the app is answering right now"
    );
    let work = &env.capabilities.work;
    work.failed(&delivery, "not now", now()).await.unwrap();
    let dave = world.dave.to_string();
    let share: &[&str] = &["grant", "page", "own", &dave, "read"];
    let shared = env.run(NOTES, world.carol, SCOPE, &[share]).await;
    assert!(shared[0].starts_with("ok:"), "{shared:?}");
    assert_eq!(
        reason(world.take_back("own", env.ada).await),
        "the new owner has already shared it or given it away"
    );
    let (_, event) = world.heard(now() + HOUR).await.unwrap();
    assert_eq!(world.notes(&["settled", &event]).await, "ok:");
    assert_eq!(
        reason(world.take_back("own", env.ada).await),
        "the app has already answered"
    );
}
