use acloud_core::iam::{By, Principal};
use acloud_core::testing::plugin_store as store;
use acloud_core::users::deletion::Fate;
use acloud_platform::{Delivery, Work, clear_farewells};
use acloud_runtime::Identity;
use std::time::Duration;

use crate::harness::{Env, NOTES, OTHER, SCOPE, user};
use crate::search::{found, index};
use crate::work::{claimed, now};

pub(crate) const RETENTION_DAYS: i64 = 30;

pub(crate) struct Leaving {
    pub(crate) env: Env,
    pub(crate) carol: i64,
    pub(crate) dave: i64,
}

impl Leaving {
    pub(crate) async fn new() -> Self {
        let env = Env::new().await;
        let carol = user(&env.cloud, "carol", "Carol", false).await;
        let dave = user(&env.cloud, "dave", "Dave", false).await;
        let world = Self { env, carol, dave };
        let (bob, carol, ada) = (world.env.bob, world.carol, world.env.ada);
        let team = [format!("{bob}=share,read"), format!("{carol}=read")];
        let both = [format!("{bob}=share,read"), format!("{ada}=share,read")];
        let alone = format!("{bob}=share,read,write");
        let steps: &[&[&str]] = &[
            &["register", "page", "own"],
            &["register", "page", "lent"],
            &["grant", "page", "lent", &carol.to_string(), "read"],
            &["shared", "page", "alone", &alone],
            &["shared", "page", "team", &team[0], &team[1]],
            &["shared", "page", "led", &both[0], &both[1]],
        ];
        let made = world.env.run(NOTES, bob, SCOPE, steps).await;
        assert!(made.iter().all(|line| line.starts_with("ok:")), "{made:?}");
        world
    }

    pub(crate) async fn remove(&self, fate: Fate) {
        let by = By::System("test");
        let users = &self.env.cloud.users;
        users
            .remove(&by, self.env.bob, fate, RETENTION_DAYS)
            .await
            .unwrap();
        if fate == Fate::Keep {
            acloud_core::testing::leaving::erase(users, self.env.bob)
                .await
                .unwrap();
        } else {
            users.steps().finish(self.env.bob).await.unwrap();
        }
    }

    pub(crate) async fn told(&self) -> (Vec<Delivery>, String) {
        let found = claimed(&self.env, now()).await;
        let told = found
            .iter()
            .find(|one| one.plugin == NOTES && one.name == "person.removed");
        let Some(Work::Event { id, .. }) = told.map(|one| &one.work) else {
            panic!("notes was not told: {found:?}");
        };
        let id = id.clone();
        (found, id)
    }

    pub(crate) async fn event(&self) -> String {
        self.told().await.1
    }

    pub(crate) async fn app(&self, plugin: &str, step: &[&str]) -> String {
        let mut call = self.env.invocation(plugin, self.env.ada, SCOPE, &[step]);
        call.caller.identity = Identity::Service(plugin.into());
        let mut said = self.env.call(call, Duration::from_secs(20)).await.unwrap();
        said.remove(0)
    }

    pub(crate) async fn notes(&self, step: &[&str]) -> String {
        self.app(NOTES, step).await
    }

    pub(crate) async fn all_done(&self) {
        for one in claimed(&self.env, now()).await {
            self.env.capabilities.work.done(&one).await.unwrap();
        }
    }

    pub(crate) async fn cleared(&self) -> u64 {
        clear_farewells(&self.env.cloud.base).await.unwrap()
    }

    pub(crate) async fn exists(&self, id: &str) -> bool {
        store::resource_number(&self.env.cloud.db, SCOPE, NOTES, id)
            .await
            .is_ok()
    }

    pub(crate) async fn holds(&self, user: i64, id: &str, action: &str) -> bool {
        let step: &[&str] = &["check", NOTES, "page", id, action];
        self.env.run(NOTES, user, SCOPE, &[step]).await == ["ok:true"]
    }

    pub(crate) async fn unmanaged(&self) -> Vec<String> {
        let by = self.env.cloud.by(self.env.ada);
        let found = self.env.cloud.app_rights.unmanaged(&by).await.unwrap();
        found.into_iter().map(|one| one.id).collect()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_hears_who_got_the_things_of_a_removed_person() {
    let world = Leaving::new().await;
    world.remove(Fate::ToUser(world.dave)).await;
    let event = world.event().await;
    assert_eq!(
        world.notes(&["receiver", &event]).await,
        format!("ok:person {}", world.dave)
    );

    let world = Leaving::new().await;
    let team = world.env.cloud.teams.create("Plans", None).await.unwrap();
    world.remove(Fate::ToTeamFolder(team.id)).await;
    let event = world.event().await;
    assert_eq!(
        world.notes(&["receiver", &event]).await,
        format!("ok:team folder {}", team.id)
    );

    let world = Leaving::new().await;
    world.remove(Fate::Keep).await;
    let event = world.event().await;
    assert_eq!(world.notes(&["receiver", &event]).await, "ok:nobody");
}

#[tokio::test(flavor = "multi_thread")]
async fn in_the_event_an_app_reads_gives_and_lets_go_the_things_of_that_person() {
    let world = Leaving::new().await;
    let (ada, carol, dave) = (world.env.ada, world.carol, world.dave);
    world.remove(Fate::Keep).await;
    let event = world.event().await;

    assert_eq!(
        world.notes(&["things", &event, "", "10"]).await,
        format!(
            "ok:page own owned [];page lent owned [user {carol}|read];page alone shared [];\
             page team shared [user {carol}|read]"
        )
    );
    assert_eq!(
        world.notes(&["things", &event, "", "1"]).await,
        "ok:page own owned [] more"
    );

    let give = async |id: &str, to: i64| {
        let step: &[&str] = &["hand-over", &event, "page", id, &to.to_string()];
        world.notes(step).await
    };
    assert_eq!(give("lent", dave).await, "err:denied:");
    assert_eq!(give("lent", carol).await, "err:denied:");
    assert_eq!(give("team", carol).await, "err:denied:");
    let taken = "err:conflict:somebody else manages it";
    assert_eq!(give("led", ada).await, taken);

    let let_go = async |id: &str| world.notes(&["let-go", &event, "page", id]).await;
    assert_eq!(let_go("own").await, "ok:");
    assert_eq!(let_go("led").await, taken);
    assert!(!world.exists("own").await && world.exists("led").await);
    assert!(
        world
            .notes(&["things", &event, "", "10"])
            .await
            .starts_with("ok:page lent")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_chosen_person_may_get_things_nobody_had_given_them() {
    let world = Leaving::new().await;
    world.remove(Fate::ToUser(world.dave)).await;
    let event = world.event().await;
    let dave = world.dave.to_string();

    for id in ["own", "lent", "alone", "team"] {
        let step = ["hand-over", &event, "page", id, &dave];
        assert_eq!(world.notes(&step).await, "ok:");
        assert_eq!(world.notes(&step).await, "err:not-found:");
        assert!(world.holds(world.dave, id, "write").await);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_app_that_is_being_told_reaches_only_the_things_of_that_person() {
    let world = Leaving::new().await;
    let env = &world.env;
    let steps: &[&[&str]] = &[
        &["register", "page", "of-carol"],
        &["enqueue", "digest", "1", "", ""],
    ];
    env.run(NOTES, world.carol, SCOPE, steps).await;
    world.remove(Fate::Keep).await;
    let (told, event) = world.told().await;
    let carol = world.carol.to_string();
    let every: [&[&str]; 4] = [
        &["receiver", &event],
        &["things", &event, "", "10"],
        &["hand-over", &event, "page", "lent", &carol],
        &["let-go", &event, "page", "own"],
    ];

    for step in every {
        assert_eq!(env.as_user(env.ada, step).await, "err:denied:", "{step:?}");
    }
    let of_other = ["ok:nobody", "ok:", "err:not-found:", "err:not-found:"];
    for (step, expected) in every.into_iter().zip(of_other) {
        assert_eq!(world.app(OTHER, step).await, expected, "{step:?}");
    }
    assert_eq!(world.notes(&["receiver", "987654"]).await, "err:denied:");
    assert_eq!(world.notes(&["receiver", "no-number"]).await, "err:denied:");
    let not_theirs = ["let-go", &event, "page", "of-carol"];
    assert_eq!(world.notes(&not_theirs).await, "err:not-found:");

    let mine = told
        .iter()
        .find(|one| one.plugin == NOTES && one.name == "person.removed")
        .unwrap();
    env.capabilities
        .work
        .failed(mine, "try again", now())
        .await
        .unwrap();
    for step in every {
        assert_eq!(world.notes(step).await, "err:denied:", "{step:?}");
    }
    assert!(world.exists("own").await && world.exists("of-carol").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn after_the_event_an_app_may_do_nothing_more() {
    let world = Leaving::new().await;
    world.remove(Fate::Keep).await;
    let (told, event) = world.told().await;
    assert_eq!(world.notes(&["receiver", &event]).await, "ok:nobody");
    for one in &told {
        world.env.capabilities.work.done(one).await.unwrap();
    }

    let late = world.notes(&["let-go", &event, "page", "own"]).await;

    assert_eq!(late, "err:denied:");
    assert!(world.exists("own").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_core_waits_for_the_apps_and_then_clears_only_what_nobody_else_has() {
    let world = Leaving::new().await;
    let env = &world.env;
    for id in ["own", "lent"] {
        let entry: &[&str] = &["index", id, id, "harbour"];
        assert_eq!(env.run(NOTES, env.bob, SCOPE, &[entry]).await, ["ok:"]);
    }
    index(env).await;
    world.remove(Fate::Keep).await;
    assert_eq!(world.cleared().await, 0, "the apps were not told yet");
    assert!(world.exists("own").await);
    assert_eq!(
        world.unmanaged().await,
        [""; 0],
        "the app may still settle it"
    );

    world.all_done().await;
    assert_eq!(world.cleared().await, 2);

    assert!(!world.exists("own").await && !world.exists("alone").await);
    for kept in ["lent", "team", "led"] {
        assert!(world.exists(kept).await, "{kept}");
    }
    assert_eq!(
        store::entries(&env.cloud.db, NOTES).await.unwrap(),
        ["lent"]
    );
    assert_eq!(found(env, world.carol, "harbour").await.len(), 1);
    assert_eq!(world.unmanaged().await, ["lent", "team"]);
    assert_eq!(world.cleared().await, 0, "a second time there is nothing");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_chosen_person_gets_what_is_still_shared_and_nothing_private() {
    let world = Leaving::new().await;
    world.remove(Fate::ToUser(world.dave)).await;
    world.all_done().await;

    world.cleared().await;

    assert!(world.holds(world.dave, "lent", "share").await);
    assert!(world.holds(world.dave, "team", "share").await);
    assert!(!world.holds(world.dave, "led", "read").await);
    assert!(!world.exists("own").await && !world.exists("alone").await);
    assert_eq!(world.unmanaged().await, [""; 0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_earlier_deletions_left_is_cleared_and_things_of_groups_are_not() {
    let world = Leaving::new().await;
    let env = &world.env;
    let group = acloud_core::testing::groups::create(&env.cloud, "Pilots")
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&env.cloud, group.id, &[world.carol])
        .await
        .unwrap();
    let member = format!("group:{}=share,read", group.id);
    let made = env
        .run(
            NOTES,
            world.carol,
            SCOPE,
            &[&["shared", "page", "pilots", &member]],
        )
        .await;
    assert_eq!(made, ["ok:"]);
    acloud_core::testing::groups::delete(&env.cloud, group.id)
        .await
        .unwrap();
    world.remove(Fate::Keep).await;
    world.all_done().await;
    store::forget_who_left(&env.cloud.db).await.unwrap();

    assert_eq!(world.cleared().await, 1);

    assert!(!world.exists("own").await);
    assert!(world.exists("pilots").await && world.exists("alone").await);
    assert_eq!(world.unmanaged().await, ["lent", "alone", "team", "pilots"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_administrator_sees_and_hands_over_what_nobody_can_manage() {
    let world = Leaving::new().await;
    let env = &world.env;
    world.remove(Fate::Keep).await;
    world.all_done().await;
    world.cleared().await;
    let rights = &env.cloud.app_rights;
    let shown = rights.unmanaged(&env.cloud.by(env.ada)).await.unwrap();
    assert_eq!(shown[0].plugin, NOTES);
    assert_eq!(shown[0].kind, "page");
    assert_eq!(shown[0].shared_with, ["Carol"]);

    let to_dave = Principal::User(world.dave);
    let refused = rights.unmanaged(&env.cloud.by(env.bob)).await;
    assert!(refused.is_err());
    let refused = rights.unmanaged(&env.cloud.by(world.carol)).await;
    assert!(matches!(refused, Err(acloud_base::Error::Forbidden)));
    let by = env.cloud.by(world.carol);
    let refused = rights
        .name_plugin_manager(&by, shown[0].number, to_dave)
        .await;
    assert!(matches!(refused, Err(acloud_base::Error::Forbidden)));

    for one in &shown {
        let by = env.cloud.by(env.ada);
        rights
            .name_plugin_manager(&by, one.number, to_dave)
            .await
            .unwrap();
        assert!(
            world.holds(world.dave, &one.id, "share").await,
            "{}",
            one.id
        );
    }
    assert!(world.holds(world.carol, "lent", "read").await);
    assert_eq!(world.unmanaged().await, [""; 0]);
}
