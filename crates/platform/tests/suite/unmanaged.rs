use acloud_base::Ask;
use acloud_base::Error;
use acloud_base::audit::Filter;
use acloud_base::audit::search;
use acloud_core::iam::{Principal, Resource};
use acloud_core::testing::plugin_store as store;
use acloud_platform::clear_farewells;

use crate::harness::{Env, NOTES, user};
use crate::rights_rules::deny;
use crate::work::{claimed, now};

struct Orphan {
    env: Env,
    carol: i64,
}

impl Orphan {
    async fn new() -> Self {
        let env = Env::new().await;
        let carol = user(&env.cloud, "carol", "Carol", false).await;
        Self { env, carol }
    }

    async fn shared(&self, id: &str, manager: &str) -> i64 {
        let member = format!("{manager}=share,read");
        let bob = self.env.bob;
        let made = self
            .env
            .run(NOTES, bob, "main", &[&["shared", "page", id, &member]])
            .await;
        assert_eq!(made, ["ok:"]);
        store::resource_number(&self.env.cloud.db, "main", NOTES, id)
            .await
            .unwrap()
    }

    async fn name(&self, actor: i64, number: i64, manager: Principal) -> Result<(), Error> {
        let rights = &self.env.cloud.app_rights;
        rights
            .name_plugin_manager(&self.env.cloud.by(actor), number, manager)
            .await
    }

    async fn holds(&self, user: i64, id: &str, action: &str) -> bool {
        let step: &[&str] = &["check", NOTES, "page", id, action];
        self.env.run(NOTES, user, "main", &[step]).await == ["ok:true"]
    }
}

fn is_refused(outcome: Result<(), Error>) -> bool {
    matches!(
        outcome,
        Err(Error::Invalid {
            field: "manager",
            ..
        })
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_manager_a_rule_keeps_from_sharing_is_replaced() {
    let world = Orphan::new().await;
    let env = &world.env;
    let dave = user(&env.cloud, "dave", "Dave", false).await;
    let number = world.shared("barred", &env.bob.to_string()).await;
    deny(env, env.bob, "share").await;
    deny(env, dave, "share").await;

    let to_barred = world.name(env.ada, number, Principal::User(dave)).await;

    assert!(is_refused(to_barred));
    let carol = Principal::User(world.carol);
    world.name(env.ada, number, carol).await.unwrap();
    assert!(world.holds(world.carol, "barred", "share").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_managed_resource_is_never_taken_over() {
    let world = Orphan::new().await;
    let env = &world.env;
    let bob = env.bob.to_string();
    let number = world.shared("kept", &bob).await;
    env.notes(&[&["register", "page", "personal"]]).await;
    let personal = store::resource_number(&env.cloud.db, "main", NOTES, "personal")
        .await
        .unwrap();
    let carol = Principal::User(world.carol);

    let managed = world.name(env.ada, number, carol).await;
    let owned = world.name(env.ada, personal, carol).await;
    let update = acloud_core::users::UserUpdate {
        display_name: "Bob".into(),
        email: None,
        is_admin: false,
        is_disabled: true,
        quota_bytes: None,
    };
    env.cloud
        .users
        .update(&acloud_core::iam::By::System("test"), env.bob, &update)
        .await
        .unwrap();
    let disabled = world.name(env.ada, number, carol).await;

    assert!(is_refused(managed) && is_refused(owned) && is_refused(disabled));
    assert!(!world.holds(world.carol, "kept", "read").await);
    let missing = world.name(env.ada, number + 1000, carol).await;
    assert!(matches!(missing, Err(Error::NotFound)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_managers_resource_gets_one_new_manager_from_an_administrator() {
    let world = Orphan::new().await;
    let env = &world.env;
    let dave = user(&env.cloud, "dave", "Dave", false).await;
    let number = world.shared("lost", &dave.to_string()).await;
    let reader = Some(world.carol);
    store::old_share(&env.cloud.db, NOTES, ("page", "lost"), reader, &["read"])
        .await
        .unwrap();
    env.cloud
        .users
        .delete(&acloud_core::iam::By::System("test"), dave)
        .await
        .unwrap();
    let carol = Principal::User(world.carol);
    assert!(is_refused(world.name(env.ada, number, carol).await));
    for one in claimed(env, now()).await {
        env.capabilities.work.done(&one).await.unwrap();
    }
    clear_farewells(&env.cloud.base).await.unwrap();
    let own = acloud_core::testing::groups::create(&env.cloud, "admins own")
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&env.cloud, own.id, &[env.ada, world.carol])
        .await
        .unwrap();
    let empty = acloud_core::testing::groups::create(&env.cloud, "empty")
        .await
        .unwrap();

    let by_stranger = world.name(env.bob, number, carol).await;
    let to_self = world.name(env.ada, number, Principal::User(env.ada)).await;
    let to_own = world.name(env.ada, number, Principal::Group(own.id)).await;
    let to_nobody = world
        .name(env.ada, number, Principal::Group(empty.id))
        .await;
    let to_unknown = world.name(env.ada, number, Principal::User(987_654)).await;

    assert!(matches!(by_stranger, Err(Error::Forbidden)));
    assert!(is_refused(to_self) && is_refused(to_own));
    assert!(is_refused(to_nobody) && is_refused(to_unknown));
    world.name(env.ada, number, carol).await.unwrap();
    assert!(world.holds(world.carol, "lost", "share").await);
    assert!(!world.holds(env.ada, "lost", "read").await);
    assert!(is_refused(world.name(env.ada, number, carol).await));
    let filter = Filter {
        action: Some("iam.plugin_resource.manager".into()),
        ..Filter::default()
    };
    let mut connection = env.cloud.base.connection().await.expect("connection");
    let ask = Ask::first(10);
    let found = search(&mut connection, &filter, &ask);
    let written = found.await.unwrap().items;
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].actor_id, Some(env.ada));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_group_and_a_kept_account_leave_a_resource_unmanaged() {
    let world = Orphan::new().await;
    let env = &world.env;
    let team = acloud_core::testing::groups::create(&env.cloud, "team")
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&env.cloud, team.id, &[env.bob])
        .await
        .unwrap();
    let by_group = world.shared("g", &format!("group:{}", team.id)).await;
    acloud_core::testing::groups::delete(&env.cloud, team.id)
        .await
        .unwrap();
    let by_account = world.shared("a", &env.bob.to_string()).await;
    env.cloud
        .users
        .remove(
            &acloud_core::iam::By::System("test"),
            env.bob,
            acloud_core::users::deletion::Fate::Keep,
            30,
        )
        .await
        .unwrap();
    let carol = Principal::User(world.carol);

    world.name(env.ada, by_group, carol).await.unwrap();
    world.name(env.ada, by_account, carol).await.unwrap();

    let number = Resource {
        kind: acloud_core::iam::Kind::Plugin,
        id: by_group,
    };
    let action = format!("plugin:{NOTES}:page:write");
    let explained = env
        .cloud
        .iam
        .explain(&env.cloud.by(env.ada), world.carol, &action, number)
        .await
        .unwrap();
    assert!(explained.decision.allowed);
}
