use acloud_core::iam::Principal;
use acloud_core::testing::plugin_store as store;
use acloud_rights::Error as CapabilityError;
use acloud_rights::resources::{Grantee, Member};

use crate::harness::{Env, NOTES, user};
use crate::lists::acting;

const PAGE: (&str, &str) = ("page", "p");

const NOTHING: &str = "`write` without `read` on kind `page` gives nothing: share `read` too";

fn member(grantee: Grantee, actions: &[&str]) -> Member {
    Member {
        grantee,
        actions: actions.iter().map(|one| (*one).to_owned()).collect(),
    }
}

async fn team_page(env: &Env, members: &[Member]) -> Result<(), CapabilityError> {
    let by = acting(env, env.ada, "main");
    let ways = &env.capabilities.resources;
    ways.register_shared(&by, "page", "p", members).await
}

async fn old_share(env: &Env, user: Option<i64>, actions: &[&str]) -> acloud_base::Result<()> {
    store::old_share(&env.cloud.db, NOTES, PAGE, user, actions).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_share_that_gives_nothing_is_refused_with_what_is_missing() {
    let env = Env::new().await;
    let by = acting(&env, env.ada, "main");
    let ways = &env.capabilities.resources;
    ways.register(&by, "page", "own").await.unwrap();
    let bob = Grantee::User(env.bob);
    let write = ["write".to_owned()];

    let shared = ways.share(&by, "page", "own", bob, &write).await;
    let members = [member(bob, &["read", "share"]), member(bob, &["write"])];
    let registered = ways.register_shared(&by, "page", "p", &members).await;

    let said = |error| match error {
        CapabilityError::Invalid(said) => said,
        other => format!("{other:?}"),
    };
    assert_eq!(shared.map(|_| ()).map_err(said), Err(NOTHING.to_owned()));
    assert_eq!(registered.map_err(said), Err(NOTHING.to_owned()));
    assert!(ways.register(&by, "page", "p").await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_manager_who_sees_a_thing_cannot_leave_it() {
    let env = Env::new().await;
    let bob = Grantee::User(env.bob);
    team_page(&env, &[member(bob, &["read", "share"])])
        .await
        .unwrap();
    old_share(&env, Some(env.ada), &["share"]).await.unwrap();
    let theirs = acting(&env, env.bob, "main");
    let ways = &env.capabilities.resources;
    let own = ways.shares(&theirs, "page", "p").await.unwrap();
    let own = own.iter().find(|share| share.grantee == bob).unwrap().id;

    let left = ways.revoke_share(&theirs, own).await;

    assert!(
        matches!(left, Err(CapabilityError::Conflict(_))),
        "{left:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_manager_does_not_take_away_what_lets_the_last_one_see() {
    let env = Env::new().await;
    let bob = Grantee::User(env.bob);
    let both = [
        member(bob, &["read", "share"]),
        member(Grantee::Everyone, &["read"]),
    ];
    team_page(&env, &both).await.unwrap();
    old_share(&env, Some(env.bob), &["share"]).await.unwrap();
    let theirs = acting(&env, env.bob, "main");
    let ways = &env.capabilities.resources;
    let all = ways.shares(&theirs, "page", "p").await.unwrap();
    let open = all.iter().find(|share| share.grantee == Grantee::Everyone);

    let hidden = ways.revoke_share(&theirs, open.unwrap().id).await;

    assert!(
        matches!(hidden, Err(CapabilityError::Conflict(_))),
        "{hidden:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_whose_only_sharer_never_saw_it_gets_a_new_manager() {
    let env = Env::new().await;
    let carol = user(&env.cloud, "carol", "Carol", false).await;
    let bob = Grantee::User(env.bob);
    team_page(&env, &[member(bob, &["read", "share"])])
        .await
        .unwrap();
    old_share(&env, Some(env.bob), &["share"]).await.unwrap();
    let number = store::resource_number(&env.cloud.db, "main", NOTES, "p")
        .await
        .unwrap();

    let rights = &env.cloud.app_rights;
    let named = rights
        .name_plugin_manager(&env.cloud.by(env.ada), number, Principal::User(carol))
        .await;

    assert!(named.is_ok(), "{named:?}");
}
