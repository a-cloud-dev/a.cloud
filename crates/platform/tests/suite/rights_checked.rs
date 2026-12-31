use std::time::Duration;

use acloud_core::testing::pending_rights as pending;
use acloud_core::testing::{groups, plugin_store as store};
use acloud_core::users::deletion::Fate;
use acloud_rights::resources::{
    Change, ClaimedEvent, Gone, Grantee, Left, Member, Resource, RoomGuard, RoomRight, Write,
    guards_of,
};
use acloud_rights::{Error, Principal};
use acloud_runtime::Identity;

use crate::everyone::set_disabled;
use crate::farewells::Leaving;
use crate::harness::{Env, NOTES, SCOPE, user};
use crate::lists::acting;
use crate::rights_commit::{reads, register, share, transaction};

pub(crate) fn words(actions: &[&str]) -> Vec<String> {
    actions.iter().map(|one| (*one).to_owned()).collect()
}

pub(crate) fn member(person: i64, actions: &[&str]) -> Member {
    Member {
        grantee: Grantee::User(person),
        actions: words(actions),
    }
}

fn guard_needing(id: &str) -> RoomGuard {
    let right = RoomRight {
        kind: "page".into(),
        id: id.into(),
        action: "read".into(),
    };
    RoomGuard {
        read: vec![vec![right]],
        write: Vec::new(),
    }
}

async fn guard_of(env: &Env, id: &str) -> Option<RoomGuard> {
    let mut connection = env.cloud.db.acquire().await.unwrap();
    let room = ("main", NOTES, "list", id);
    let found = guards_of(&mut connection, &[room]).await.unwrap();
    found.into_values().next()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_guard_does_not_replace_the_stricter_one_of_another_call() {
    let env = Env::new().await;
    let ways = &env.capabilities.resources;
    let by = acting(&env, env.ada, "main");
    ways.register(&by, "list", "l").await.unwrap();
    for id in ["open", "strict"] {
        ways.register(&by, "page", id).await.unwrap();
    }
    let mut older = transaction(&env, env.ada);
    older.begin().await.unwrap();
    let said = Write::Guard {
        kind: "list".into(),
        id: "l".into(),
        guard: guard_needing("open"),
    };
    older.pend(said).await.unwrap();
    ways.guard_live_room(&by, "list", "l", &guard_needing("strict"))
        .await
        .unwrap();

    let committed = older.commit().await;

    assert!(
        matches!(committed, Err(Error::Conflict(_))),
        "{committed:?}"
    );
    assert_eq!(guard_of(&env, "l").await, Some(guard_needing("strict")));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_is_not_handed_to_somebody_disabled_meanwhile() {
    let env = Env::migrated().await;
    let by = acting(&env, env.ada, "main");
    env.capabilities
        .resources
        .register(&by, "page", "p")
        .await
        .unwrap();
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    let away = Write::Transfer {
        kind: "page".into(),
        id: "p".into(),
        owner: env.bob,
    };
    tx.pend(away).await.unwrap();
    set_disabled(&env, true).await;

    let committed = tx.commit().await;

    assert!(committed.is_err(), "{committed:?}");
    assert!(reads(&env, env.ada, "p").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_thing_keeps_a_manager_who_is_still_there_at_the_commit() {
    let env = Env::new().await;
    let ways = &env.capabilities.resources;
    let by = acting(&env, env.ada, "main");
    let manage = ["read", "share"];
    let members = [member(env.ada, &manage), member(env.bob, &manage)];
    ways.register_shared(&by, "page", "p", &members)
        .await
        .unwrap();
    let mine = ways.shares(&by, "page", "p").await.unwrap()[0].id;
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    tx.pend(Write::Revoke { share: mine }).await.unwrap();
    set_disabled(&env, true).await;

    let committed = tx.commit().await;

    assert!(
        matches!(committed, Err(Error::Conflict(_))),
        "{committed:?}"
    );
    assert!(reads(&env, env.ada, "p").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_withdrawn_grant_of_the_app_ends_what_waits() {
    let env = Env::new().await;
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    tx.pend(register("p")).await.unwrap();
    let withdrawn =
        pending::withdraw_grant(&env.cloud.db, NOTES, "acloud:platform/authorization").await;
    assert_eq!(withdrawn.unwrap(), 1);

    let committed = tx.commit().await;

    assert!(matches!(committed, Err(Error::Denied)), "{committed:?}");
    let kept = store::resource_number(&env.cloud.db, SCOPE, NOTES, "p").await;
    assert!(kept.is_err(), "{kept:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_right_held_through_a_group_and_lost_meanwhile_commits_nothing() {
    let env = Env::new().await;
    let ways = &env.capabilities.resources;
    let by = acting(&env, env.ada, "main");
    let group = groups::create(&env.cloud, "crew").await.unwrap().id;
    groups::set_members(&env.cloud, group, &[env.bob])
        .await
        .unwrap();
    ways.register(&by, "page", "p").await.unwrap();
    let both = words(&["read", "share"]);
    ways.share(&by, "page", "p", Grantee::Group(group), &both)
        .await
        .unwrap();
    let mut tx = transaction(&env, env.bob);
    tx.begin().await.unwrap();
    tx.pend(share("p", env.ada, &["read"])).await.unwrap();
    groups::set_members(&env.cloud, group, &[]).await.unwrap();

    let committed = tx.commit().await;

    assert!(committed.is_err(), "{committed:?}");
    assert_eq!(ways.shares(&by, "page", "p").await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_calls_that_cross_each_other_end_with_one_commit_and_one_conflict() {
    let env = Env::migrated().await;
    let ways = &env.capabilities.resources;
    let by = acting(&env, env.ada, "main");
    let carol = user(&env.cloud, "carol", "Carol", false).await;
    for id in ["p", "q"] {
        ways.register(&by, "page", id).await.unwrap();
    }
    for _ in 0..10 {
        let mut first = transaction(&env, env.ada);
        let mut second = transaction(&env, env.ada);
        for (tx, person, order) in [
            (&mut first, env.bob, ["p", "q"]),
            (&mut second, carol, ["q", "p"]),
        ] {
            tx.begin().await.unwrap();
            for id in order {
                tx.pend(share(id, person, &["read"])).await.unwrap();
            }
        }

        let ends = tokio::time::timeout(Duration::from_secs(20), async {
            tokio::join!(first.commit(), second.commit())
        });
        let ends = ends.await.unwrap();

        assert!(
            matches!(
                ends,
                (Ok(()), Err(Error::Conflict(_))) | (Err(Error::Conflict(_)), Ok(()))
            ),
            "{ends:?}"
        );
        for share in ways.shares(&by, "page", "p").await.unwrap() {
            ways.revoke_share(&by, share.id).await.unwrap();
        }
        for share in ways.shares(&by, "page", "q").await.unwrap() {
            ways.revoke_share(&by, share.id).await.unwrap();
        }
    }
}

async fn told(world: &Leaving) -> (acloud_rights::Call, ClaimedEvent) {
    let event = world.event().await;
    let mut by = acting(&world.env, world.env.ada, SCOPE);
    by.principal = Principal::Service(NOTES.into());
    by.scope = SCOPE.to_owned();
    let claim = ClaimedEvent {
        scope: SCOPE.to_owned(),
        event,
    };
    (by, claim)
}

async fn held_farewell(world: &Leaving, id: &str, gone: Gone) -> (acloud_rights::Call, Change) {
    let (by, claim) = told(world).await;
    let left = Left {
        by: &by,
        person: world.env.bob,
    };
    let thing = Resource {
        owner: NOTES.into(),
        kind: "page".into(),
        id: id.into(),
    };
    let mut change = Change::default();
    let ways = &world.env.capabilities.resources;
    ways.pend_left(left, claim, &mut change, (thing, gone))
        .await
        .unwrap();
    (by, change)
}

async fn written(
    world: &Leaving,
    by: &acloud_rights::Call,
    change: &Change,
) -> acloud_rights::Result<()> {
    let ways = &world.env.capabilities.resources;
    let mut tx = ways.db().begin().await.unwrap();
    ways.write_on(&mut tx, by, change).await?;
    tx.commit().await.unwrap();
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_farewell_gives_nothing_to_somebody_disabled_meanwhile() {
    let world = Leaving::new().await;
    world.remove(Fate::ToUser(world.dave)).await;
    let gone = Gone::HandOver { to: world.dave };
    let (by, change) = held_farewell(&world, "own", gone).await;
    let users = &world.env.cloud.users;
    let admin = acloud_core::iam::By::System("test");
    users.set_disabled(&admin, world.dave, true).await.unwrap();

    let ended = written(&world, &by, &change).await;

    assert!(ended.is_err(), "{ended:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_app_lets_go_is_out_of_the_search_with_the_same_commit() {
    let world = Leaving::new().await;
    let step: &[&str] = &["index", "only", "alone", "harbour"];
    let mut call = world.env.invocation(NOTES, world.env.bob, SCOPE, &[step]);
    call.caller.identity = Identity::User(world.env.bob.to_string().into());
    let said = world.env.call(call, Duration::from_secs(20)).await.unwrap();
    assert_eq!(said, ["ok:"]);
    crate::search::index(&world.env).await;
    let db = &world.env.cloud.db;
    assert_eq!(pending::search_entries_about(db, "alone").await.unwrap(), 1);
    world.remove(Fate::Keep).await;
    let (by, change) = held_farewell(&world, "alone", Gone::LetGo).await;

    written(&world, &by, &change).await.unwrap();

    assert_eq!(pending::search_entries_about(db, "alone").await.unwrap(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_farewell_holds_nothing_back_beside_what_waits() {
    let world = Leaving::new().await;
    let dave = world.dave.to_string();
    world.remove(Fate::ToUser(world.dave)).await;
    let event = world.event().await;
    let give: &[&str] = &["hand-over", &event, "page", "own", &dave];
    let leave: &[&str] = &["leave", &event, "page", "alone", "a note", "1"];
    let settled: &[&str] = &["settled", &event];
    let mut call = world.env.invocation(
        NOTES,
        world.env.ada,
        SCOPE,
        &[&["begin"], give, leave, settled],
    );
    call.caller.identity = Identity::Service(NOTES.into());

    let said = world.env.call(call, Duration::from_secs(20)).await.unwrap();

    assert!(said[2].starts_with("err:invalid"), "{said:?}");
    assert!(said[3].starts_with("err:invalid"), "{said:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn somebody_disabled_meanwhile_is_given_no_share() {
    let env = Env::migrated().await;
    let by = acting(&env, env.ada, "main");
    let ways = &env.capabilities.resources;
    ways.register(&by, "page", "p").await.unwrap();
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    tx.pend(share("p", env.bob, &["read"])).await.unwrap();
    set_disabled(&env, true).await;

    let committed = tx.commit().await;

    assert!(
        matches!(committed, Err(Error::Conflict(_))),
        "{committed:?}"
    );
    assert!(ways.shares(&by, "page", "p").await.unwrap().is_empty());
}
