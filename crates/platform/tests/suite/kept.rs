use std::collections::BTreeMap;

use acloud_base::Ask;
use acloud_base::Error;
use acloud_base::audit::{Filter, search as audited};
use acloud_core::iam::{By, Principal};
use acloud_core::testing::plugin_store as store;
use acloud_core::users::deletion::Fate;
use acloud_platform::{Claim, Delivery, Work, purge_app};
use acloud_rights::resources::{Decision, Unmanaged};

use crate::farewells::Leaving;
use crate::harness::{NOTES, OTHER, SCOPE};
use crate::manifest::manifest;
use crate::notifications::bell;
use crate::search::index;
use crate::staging::stage;
use crate::switching::{turn, uninstall};
use crate::work::{claimed, now};

const SECOND: i64 = 1_000_000;
const HALF_A_DAY: i64 = 12 * 3600;

impl Leaving {
    pub(crate) async fn left(&self) {
        self.remove(Fate::Keep).await;
        let (told, event) = self.told().await;
        let said = self
            .notes(&["leave", &event, "page", "own", "bob@example.org", "2048"])
            .await;
        assert_eq!(said, "ok:");
        self.done(&told).await;
    }

    pub(crate) async fn done(&self, told: &[Delivery]) {
        for one in told {
            self.env.capabilities.work.done(one).await.unwrap();
        }
    }

    pub(crate) async fn shown(&self) -> Vec<Unmanaged> {
        let by = self.env.cloud.by(self.env.ada);
        self.env.cloud.app_rights.unmanaged(&by).await.unwrap()
    }

    pub(crate) async fn one(&self, id: &str) -> Unmanaged {
        let found = self.shown().await;
        let named = found.into_iter().find(|one| one.id == id);
        named.expect("the thing is shown")
    }

    pub(crate) async fn give(&self, id: &str, to: i64) -> Result<(), Error> {
        let number = store::resource_number(&self.env.cloud.db, SCOPE, NOTES, id)
            .await
            .unwrap();
        let by = self.env.cloud.by(self.env.ada);
        let rights = &self.env.cloud.app_rights;
        rights
            .name_plugin_manager(&by, number, Principal::User(to))
            .await
    }

    pub(crate) async fn delete(&self, id: &str, by: i64) -> Result<(), Error> {
        let number = store::resource_number(&self.env.cloud.db, SCOPE, NOTES, id)
            .await
            .unwrap();
        let rights = &self.env.cloud.app_rights;
        rights.delete_left(&self.env.cloud.by(by), number).await
    }

    pub(crate) async fn heard(&self, at: i64) -> Option<(Delivery, String)> {
        let found = claimed(&self.env, at).await;
        let mut things = found
            .into_iter()
            .filter(|one| one.name.starts_with("thing."));
        let one = things.next()?;
        assert!(things.next().is_none(), "one app hears it once");
        let Work::Event { id, .. } = &one.work else {
            panic!("not an event: {one:?}");
        };
        let id = id.clone();
        Some((one, id))
    }
}

pub(crate) fn about(one: &Delivery) -> String {
    match &one.work {
        Work::Event {
            source,
            subject_kind,
            subject_id,
            ..
        } => format!(
            "{} {source} {} {subject_kind} {subject_id}",
            one.plugin, one.name
        ),
        other => panic!("not an event: {other:?}"),
    }
}

pub(crate) async fn trail(world: &Leaving, action: &str) -> usize {
    let filter = Filter {
        action: Some(action.into()),
        ..Filter::default()
    };
    let mut c = world.env.cloud.base.connection().await.unwrap();
    let ask = Ask::first(50);
    audited(&mut c, &filter, &ask).await.unwrap().items.len()
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_app_leaves_stays_and_only_administrators_see_its_name_and_size() {
    let world = Leaving::new().await;
    let env = &world.env;
    let entry: &[&str] = &["index", "own", "own", "harbour"];
    assert_eq!(env.run(NOTES, env.bob, SCOPE, &[entry]).await, ["ok:"]);
    index(env).await;
    world.left().await;

    world.cleared().await;

    let one = world.one("own").await;
    let kept = one.left.clone().unwrap();
    assert_eq!(kept.name.as_deref(), Some("bob@example.org"));
    assert_eq!((kept.size, kept.decided), (Some(2048), None));
    assert!(one.is_on);
    for person in [env.ada, world.carol, world.dave] {
        assert!(!world.holds(person, "own", "read").await);
    }
    assert_eq!(store::entries(&env.cloud.db, NOTES).await.unwrap(), [""; 0]);
    let by = env.cloud.by(world.carol);
    let refused = env.cloud.app_rights.unmanaged(&by).await;
    assert!(matches!(refused, Err(Error::Forbidden)));
    assert_eq!(trail(&world, "component.leave").await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_is_one_short_line_without_hidden_signs() {
    let world = Leaving::new().await;
    let long = "x".repeat(500);
    let names = [
        ("a", " Plans\n\tof\u{202e} Bob\u{0} ", Some("Plans of Bob")),
        ("b", "\u{200b}\u{2066}\n", None),
        ("c", &long, Some(&long[..120])),
    ];
    for (id, name, _) in names {
        let step = ["leave-later", "page", id, name, ""];
        assert_eq!(world.notes(&step).await, "ok:");
    }

    for (id, _, expected) in names {
        let kept = world.one(id).await.left.unwrap();
        assert_eq!((kept.name.as_deref(), kept.size), (expected, None));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_leaves_only_what_nobody_has_and_only_by_itself() {
    let world = Leaving::new().await;
    let env = &world.env;
    let later = async |id: &str| {
        world
            .notes(&["leave-later", "page", id, "Taken", "1"])
            .await
    };
    let taken = "err:conflict:others still have it";
    for id in ["own", "lent", "alone", "led"] {
        assert_eq!(later(id).await, taken, "{id}");
    }
    let by_a_person: &[&str] = &["leave-later", "page", "new", "Mine", "1"];
    let refused = env.run(NOTES, env.ada, SCOPE, &[by_a_person]).await;
    assert_eq!(refused, ["err:denied:"]);
    let unknown = world
        .notes(&["leave-later", "teapot", "new", "Mine", "1"])
        .await;
    assert!(unknown.starts_with("err:invalid:"), "{unknown}");

    world.remove(Fate::Keep).await;
    let (told, event) = world.told().await;
    let leave = async |id: &str| {
        world
            .notes(&["leave", &event, "page", id, "Taken", "1"])
            .await
    };
    assert_eq!(leave("lent").await, taken);
    assert_eq!(leave("led").await, "err:conflict:somebody else manages it");
    assert_eq!(leave("nothing").await, "err:not-found:");
    assert_eq!(leave("alone").await, "ok:");
    world.done(&told).await;
    assert_eq!(leave("own").await, "err:denied:");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_job_leaves_what_lost_its_registration_and_may_correct_the_name() {
    let world = Leaving::new().await;
    for (name, size) in [("old@example.org", "1"), ("new@example.org", "2")] {
        let step = ["leave-later", "page", "locked", name, size];
        assert_eq!(world.notes(&step).await, "ok:");
    }

    world.cleared().await;

    let kept = world.one("locked").await.left.unwrap();
    assert_eq!(kept.name.as_deref(), Some("new@example.org"));
    world.delete("locked", world.env.ada).await.unwrap();
    let step = ["leave-later", "page", "locked", "again", "3"];
    let late = world.notes(&step).await;
    assert_eq!(late, "err:conflict:an administrator has already decided");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_handed_over_belongs_to_the_person_and_only_its_app_hears_it() {
    let world = Leaving::new().await;
    let env = &world.env;
    world.left().await;
    assert!(world.give("own", env.ada).await.is_err(), "not to oneself");

    world.give("own", world.dave).await.unwrap();

    assert!(world.holds(world.dave, "own", "delete").await);
    let one = world.one("own").await.left.unwrap();
    assert_eq!(one.decided, Some(Decision::Given));
    assert!(
        bell(env, world.dave).await.is_empty(),
        "the app comes first"
    );
    let (delivery, event) = world.heard(now()).await.unwrap();
    assert_eq!(
        about(&delivery),
        "notes platform thing.handed-over page own"
    );
    let dave = world.dave.to_string();
    assert_eq!(
        world.notes(&["new-owner", &event]).await,
        format!("ok:{dave}")
    );
    assert_eq!(
        env.as_user(env.ada, &["settled", &event]).await,
        "err:denied:"
    );
    assert_eq!(world.app(OTHER, &["settled", &event]).await, "err:denied:");
    assert_eq!(world.notes(&["settled", &event]).await, "ok:");
    assert_eq!(world.notes(&["settled", &event]).await, "ok:");
    assert!(!world.unmanaged().await.contains(&"own".to_owned()));
    assert_eq!(
        bell(env, world.dave).await,
        ["notes “bob@example.org” now belongs to you /apps/notes"]
    );
    assert_eq!(trail(&world, "iam.plugin_resource.manager").await, 1);
    assert_eq!(trail(&world, "component.settle").await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_thing_stays_until_its_app_has_answered() {
    let world = Leaving::new().await;
    let env = &world.env;
    world.left().await;
    let by_carol = world.delete("own", world.carol).await;
    assert!(matches!(by_carol, Err(Error::Forbidden)));

    world.delete("own", env.ada).await.unwrap();

    assert!(world.delete("own", env.ada).await.is_err());
    assert!(world.give("own", world.dave).await.is_err());
    world.cleared().await;
    let one = world.one("own").await.left.unwrap();
    assert_eq!(one.decided, Some(Decision::Delete));
    let (delivery, event) = world.heard(now()).await.unwrap();
    assert_eq!(about(&delivery), "notes platform thing.deleted page own");
    assert_eq!(world.notes(&["new-owner", &event]).await, "ok:nobody");
    assert_eq!(world.notes(&["settled", &event]).await, "ok:");
    assert!(!world.exists("own").await);
    assert_eq!(trail(&world, "iam.plugin_resource.delete").await, 1);
    assert_eq!(trail(&world, "component.unregister").await, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_administrator_decided_is_never_a_question_of_its_own() {
    let world = Leaving::new().await;
    let cloud = &world.env.cloud;
    let next = stage(cloud, NOTES, "9.0.0", &manifest()).await.unwrap();
    let mut c = cloud.base.connection().await.unwrap();

    let asked = acloud_apps::subscriptions(&mut c, SCOPE, &[next])
        .await
        .unwrap();

    assert!(asked.iter().any(|one| one.name == "person.removed"));
    assert!(asked.iter().all(|one| !one.name.starts_with("thing.")));
}

#[tokio::test(flavor = "multi_thread")]
async fn only_what_was_left_can_be_deleted() {
    let world = Leaving::new().await;
    world.remove(Fate::Keep).await;
    world.all_done().await;
    world.cleared().await;

    for id in ["lent", "team", "led"] {
        let refused = world.delete(id, world.env.ada).await;
        assert!(matches!(refused, Err(Error::Invalid { .. })), "{id}");
        assert!(world.exists(id).await);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_that_was_given_up_comes_again_until_it_is_answered() {
    let world = Leaving::new().await;
    let env = &world.env;
    world.left().await;
    world.delete("own", env.ada).await.unwrap();
    let mut at = now();
    for _ in 0..10 {
        let (delivery, _) = world.heard(at).await.unwrap();
        let work = &env.capabilities.work;
        work.failed(&delivery, "not now", at).await.unwrap();
        at += 3600 * SECOND;
    }
    assert!(world.heard(at).await.is_none(), "it was given up");

    world.cleared().await;
    world.cleared().await;

    let (delivery, event) = world.heard(at).await.unwrap();
    assert_eq!(about(&delivery), "notes platform thing.deleted page own");
    env.capabilities.work.done(&delivery).await.unwrap();
    assert!(world.exists("own").await, "done without a word");
    world.cleared().await;
    assert_ne!(world.heard(at).await.unwrap().1, event);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_that_is_off_is_waited_for_and_one_removed_with_its_data_leaves_nothing() {
    let world = Leaving::new().await;
    let env = &world.env;
    world.left().await;
    world.delete("own", env.ada).await.unwrap();
    turn(&env.cloud, NOTES, false).await.unwrap();

    let one = world.one("own").await;
    assert!(!one.is_on);
    let claim = Claim {
        now: now() + HALF_A_DAY * SECOND,
        running: &BTreeMap::new(),
        per_plugin: 100,
        limit: 100,
    };
    let work = &env.capabilities.work;
    assert!(work.claim(SCOPE, claim).await.unwrap().is_empty());

    uninstall(&env.cloud, NOTES).await.unwrap();
    assert_eq!(world.unmanaged().await, [""; 0]);
    purge_app(&env.cloud, &env.sql, NOTES, &By::System("test"))
        .await
        .unwrap();
    assert!(!world.exists("own").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn who_gets_a_thing_and_leaves_before_the_app_answers_leaves_it_again() {
    let world = Leaving::new().await;
    let env = &world.env;
    world.left().await;
    world.give("own", world.dave).await.unwrap();
    let (_, event) = world.heard(now()).await.unwrap();
    let users = &env.cloud.users;
    let by = By::System("test");
    users.remove(&by, world.dave, Fate::Keep, 30).await.unwrap();
    users.purge(&by, world.dave).await.unwrap();

    assert_eq!(world.notes(&["new-owner", &event]).await, "ok:nobody");
    assert_eq!(world.notes(&["settled", &event]).await, "ok:");
    assert!(
        world.exists("own").await,
        "the app hears of this person too"
    );
    let again = world.event().await;
    let step = ["leave", &again, "page", "own", "bob@example.org", "1"];
    assert_eq!(world.notes(&step).await, "ok:");
    assert!(world.one("own").await.left.unwrap().decided.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_list_shows_the_50_oldest_of_an_app_and_counts_the_rest() {
    let world = Leaving::new().await;
    for number in 0..52 {
        let id = format!("n{number}");
        let step = ["leave-later", "page", &id, &id, ""];
        assert_eq!(world.notes(&step).await, "ok:");
    }
    let step = ["leave-later", "page", "single", "One of others", ""];
    assert_eq!(world.app(OTHER, &step).await, "ok:");

    let shown = world.shown().await;

    let (notes, other): (Vec<_>, Vec<_>) = shown.iter().partition(|one| one.plugin == NOTES);
    assert_eq!((notes.len(), other.len()), (50, 1));
    assert!(notes.iter().all(|one| one.of_app == 52) && other[0].of_app == 1);
    assert_eq!((notes[0].id.as_str(), notes[49].id.as_str()), ("n0", "n49"));
}
