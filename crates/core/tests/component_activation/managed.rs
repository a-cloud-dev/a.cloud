use std::collections::BTreeSet;

use acloud_apps::management::{Ending, Owned, Withdraw, adopt, end, hand_back, managed, stop};
use acloud_apps::{ArtifactRef, Change, ComponentError, Cutover, Expected, To};
use acloud_base::Error;
use acloud_core::iam::{By, Client};
use acloud_core::testing::committed;
use acloud_people::managers::{Ability, ManagerKey, NewKey, end_key, make_key, open_key};
use sqlx::PgPool;

use crate::samples::{client, is_forbidden, permitted, source, turned};
use crate::support::{Chain, QUERY, SCOPE, TestResult, World, chain, spec, world};
use crate::who_may::{administrator, everything};

const LEFT_OPEN: [(&str, &str); 20] = [
    ("plan_switch", "it only looks"),
    ("switch to releases", "the same releases change nothing"),
    ("switch to a generation", "the same releases change nothing"),
    ("remove_outdated", "it tidies away what no app uses"),
    ("forget", "the app is not installed, so nobody manages it"),
    ("trust_authority", "the key belongs to no managed source"),
    ("record_sync", "reading a source changes no app"),
    ("still_current", "reading a source changes no app"),
    ("keep_index", "a source may withdraw its apps"),
    ("tell_silence", "it only tells the administrators"),
    ("tell_future_date", "it only tells the administrators"),
    (
        "set_token",
        "a token is never in a file, a person enters it",
    ),
    (
        "forget_token",
        "a token is never in a file, a person enters it",
    ),
    (
        "answer_author",
        "an administrator decides about the author, no manager can",
    ),
    ("replace", "pictures of a source, not of an app"),
    ("begin_run", "it changes no app"),
    ("end_run", "it changes no app"),
    ("undo_run", "it undoes only what a failed change brought"),
    (
        "give_up_runs",
        "it undoes only what a failed change brought",
    ),
    ("require_stored", "it only looks, for the manager"),
];

const ONLY_FOR_PEOPLE: [&str; 1] = ["overrule"];

pub fn wanted(manager: &str, abilities: &[Ability], apps: &[&str]) -> NewKey {
    NewKey {
        manager: manager.to_owned(),
        name: "ci".to_owned(),
        abilities: abilities.iter().copied().collect::<BTreeSet<_>>(),
        networks: Vec::new(),
        apps: apps.iter().map(|app| (*app).to_owned()).collect(),
        takes_over: true,
        days: 30,
    }
}

pub const OF_APPS: [Ability; 3] = [Ability::ReadApps, Ability::WriteApps, Ability::ApproveApps];

pub async fn key(world: &World, maker: i64, new: &NewKey) -> TestResult<ManagerKey> {
    let by = world.cloud.by(maker);
    let (_, secret) = committed(&world.cloud, async |tx| make_key(tx, new, &by).await).await?;
    let opened = committed(&world.cloud, async |tx| {
        open_key(tx, &secret, "192.0.2.7").await
    })
    .await?;
    Ok(opened.on("office")?)
}

pub fn by_key<'a>(world: &'a World, key: &ManagerKey) -> By<'a> {
    By::Manager(&world.cloud.iam, key.clone(), client())
}

pub async fn taken(world: &World, by: &By<'_>, apps: &[&str]) -> TestResult {
    committed(&world.cloud, async |tx| {
        for app in apps {
            adopt(tx, Owned::App(app), by).await?;
        }
        Ok::<_, ComponentError>(())
    })
    .await?;
    Ok(())
}

pub async fn started(db: PgPool) -> TestResult<(World, Chain, i64, ManagerKey)> {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let root = administrator(&world, "root").await?;
    let first = key(&world, root, &wanted("terraform-prod", &Ability::ALL, &[])).await?;
    Ok((world, chain, root, first))
}

#[sqlx::test]
async fn nobody_but_its_manager_changes_a_managed_app(db: PgPool) -> TestResult {
    let (world, chain, root, first) = started(db).await?;
    let other = key(&world, root, &wanted("somebody", &Ability::ALL, &[])).await?;
    let by = by_key(&world, &first);
    world.stage(spec("other")).await?;
    taken(&world, &by, &["app", "middle", "base", "other"]).await?;
    committed(&world.cloud, async |tx| {
        acloud_apps::registries::add(tx, &source(), &by).await?;
        acloud_apps::pools::set_pool(tx, "chat", 1, &by).await
    })
    .await?;

    for stranger in [
        world.cloud.by(root),
        By::System("test"),
        by_key(&world, &other),
    ] {
        let through: Vec<_> = everything(&world, &chain, &stranger)
            .await?
            .into_iter()
            .filter(|(_, outcome)| !matches!(outcome, Err(ComponentError::Managed { .. })))
            .filter(|(name, _)| !LEFT_OPEN.iter().any(|(open, _)| open == name))
            .filter(|(name, outcome)| !(ONLY_FOR_PEOPLE.contains(name) && is_forbidden(outcome)))
            .collect();
        assert!(through.is_empty(), "{through:?}");
    }
    let refused: Vec<_> = everything(&world, &chain, &by)
        .await?
        .into_iter()
        .filter(|(_, outcome)| matches!(outcome, Err(error) if error.is_of_management()))
        .collect();
    assert!(refused.is_empty(), "{refused:?}");
    Ok(())
}

#[sqlx::test]
async fn a_manager_leaves_apps_alone_that_it_does_not_manage(db: PgPool) -> TestResult {
    let (world, _, _, first) = started(db).await?;
    let by = by_key(&world, &first);

    let refused = turned(&world, false, &by).await;

    assert!(
        matches!(refused, Err(ComponentError::NotTaken { .. })),
        "{refused:?}"
    );
    taken(&world, &by, &["base"]).await?;
    turned(&world, false, &by).await?;
    let ManagerKey { set, .. } = &first;
    assert_eq!(set, "office");
    let elsewhere = ManagerKey {
        set: "school".to_owned(),
        ..first
    };
    let refused = turned(&world, true, &by_key(&world, &elsewhere)).await;
    assert!(matches!(refused, Err(ComponentError::InSet { ref set, .. }) if set == "office"));
    Ok(())
}

#[sqlx::test]
async fn an_emergency_stops_the_manager_until_it_is_handed_back(db: PgPool) -> TestResult {
    let (world, chain, root, first) = started(db).await?;
    let (by, anna) = (by_key(&world, &first), world.cloud.by(root));
    taken(&world, &by, &["base", "app"]).await?;
    let off = async |why: &str, by: &By<'_>| {
        committed(&world.cloud, async |tx| {
            stop(tx, Withdraw::App("base"), why, by).await
        })
        .await
    };

    assert!(matches!(
        off(" ", &anna).await,
        Err(ComponentError::Core(Error::Invalid { .. }))
    ));
    assert!(matches!(
        off("mine", &by).await,
        Err(ComponentError::Core(Error::Forbidden))
    ));
    off("sends to wrong people", &anna).await?;

    let refused = turned(&world, true, &by).await.expect_err("stopped");
    let sentence = refused.to_string();
    assert!(
        sentence.starts_with("base was switched off by root on "),
        "{sentence}"
    );
    assert!(sentence.ends_with(
        ": 'sends to wrong people'. An administrator must hand it back on its page first."
    ));
    assert!(matches!(
        turned(&world, true, &anna).await,
        Err(ComponentError::Managed { .. })
    ));
    let connection = Withdraw::Connection(&chain.query);
    committed(&world.cloud, async |tx| {
        stop(tx, connection, "leaks", &anna).await
    })
    .await?;
    let connected = permitted(&world, Change::Connect(&chain.query), &by).await;
    assert!(matches!(connected, Err(ComponentError::Stopped(_))));

    let handed = committed(&world.cloud, async |tx| hand_back(tx, "base", &by).await).await;
    assert!(matches!(
        handed,
        Err(ComponentError::Core(Error::Forbidden))
    ));
    committed(&world.cloud, async |tx| hand_back(tx, "base", &anna).await).await?;
    turned(&world, true, &by).await?;
    let still = permitted(&world, Change::Connect(&chain.query), &by).await;
    assert!(matches!(still, Err(ComponentError::Stopped(ref one)) if one.name == "app"));
    committed(&world.cloud, async |tx| hand_back(tx, "app", &anna).await).await?;
    permitted(&world, Change::Connect(&chain.query), &by).await?;
    assert_eq!(world.audited("component.emergency").await?, 2);
    assert_eq!(world.audited("component.hand_back").await?, 2);
    Ok(())
}

#[sqlx::test]
async fn the_end_of_the_management_frees_the_app_and_changes_nothing_else(
    db: PgPool,
) -> TestResult {
    let (world, chain, root, first) = started(db).await?;
    let (by, anna) = (by_key(&world, &first), world.cloud.by(root));
    taken(&world, &by, &["base", "app"]).await?;
    let before = world.active_generation(SCOPE).await?;

    let refused = committed(&world.cloud, async |tx| {
        end(tx, Ending::AllOf("terraform-prod"), &by).await
    })
    .await;
    assert!(matches!(
        refused,
        Err(ComponentError::Core(Error::Forbidden))
    ));
    committed(&world.cloud, async |tx| {
        end(tx, Ending::One(Owned::App("base")), &anna).await
    })
    .await?;
    turned(&world, false, &anna).await?;
    committed(&world.cloud, async |tx| {
        end(tx, Ending::AllOf("terraform-prod"), &anna).await
    })
    .await?;

    assert!(
        managed(&mut *world.cloud.connection().await?)
            .await?
            .is_empty()
    );
    assert_eq!(world.active_generation(SCOPE).await?, before);
    permitted(&world, Change::Disconnect(&chain.query), &anna).await?;
    Ok(())
}

async fn moved(world: &World, to: &[&ArtifactRef], by: &By<'_>) -> Result<(), ComponentError> {
    let releases: Vec<ArtifactRef> = to.iter().map(|one| (*one).clone()).collect();
    committed(&world.cloud, async |tx| {
        let to = To::Releases(&releases);
        acloud_apps::switch(tx, SCOPE, to, Expected::Current, Cutover::Drain, by).await
    })
    .await
    .map(drop)
}

#[sqlx::test]
async fn a_change_of_others_reaches_a_managed_app_only_through_the_same_connections(
    db: PgPool,
) -> TestResult {
    let (world, chain, root, first) = started(db).await?;
    let (by, anna) = (by_key(&world, &first), world.cloud.by(root));
    taken(&world, &by, &["app"]).await?;
    let newer = world
        .stage(spec("middle").version("1.1.0").offers(QUERY))
        .await?;
    let system = By::System("test");

    let renewed = acloud_apps::ComponentEdge {
        provider_digest: newer.digest.clone(),
        ..chain.query.clone()
    };
    let refused = permitted(&world, Change::Connect(&renewed), &anna).await;
    assert!(
        matches!(refused, Err(ComponentError::Managed { .. })),
        "{refused:?}"
    );
    permitted(&world, Change::Connect(&renewed), &by).await?;
    moved(&world, &[&chain.app, &newer, &chain.base], &anna).await?;

    let newer_app = world.stage(spec("app").version("1.1.0")).await;
    assert!(newer_app.is_err());
    let gone = moved(&world, &[&newer, &chain.base], &anna).await;
    assert!(
        matches!(gone, Err(ComponentError::Managed { .. })),
        "{gone:?}"
    );
    let gone = moved(&world, &[&newer, &chain.base], &system).await;
    assert!(
        matches!(gone, Err(ComponentError::Managed { .. })),
        "{gone:?}"
    );
    moved(&world, &[&chain.app, &newer], &anna).await?;
    Ok(())
}

#[sqlx::test]
async fn a_key_does_only_what_it_may_and_only_as_long_as_its_maker_may(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let maker = administrator(&world, "maker").await?;
    taken(&world, &by_key(&world, &first), &["base", "app"]).await?;
    let looks = key(
        &world,
        root,
        &wanted("terraform-prod", &[Ability::ReadApps], &[]),
    )
    .await?;
    let narrow = key(&world, root, &wanted("terraform-prod", &OF_APPS, &["app"])).await?;
    let ended = key(&world, root, &wanted("terraform-prod", &Ability::ALL, &[])).await?;
    let orphan = key(&world, maker, &wanted("terraform-prod", &Ability::ALL, &[])).await?;
    turned(&world, false, &by_key(&world, &orphan)).await?;
    committed(&world.cloud, async |tx| {
        end_key(tx, ended.id, "leaked", &world.cloud.by(root)).await
    })
    .await?;
    sqlx::query("UPDATE users SET is_admin = false WHERE id = $1")
        .bind(maker)
        .execute(&world.db)
        .await?;
    sqlx::query("UPDATE users SET is_admin = true WHERE id = $1")
        .bind(maker)
        .execute(&world.db)
        .await?;

    for refused in [looks, narrow, ended, orphan] {
        let outcome = turned(&world, true, &by_key(&world, &refused)).await;
        assert!(
            matches!(outcome, Err(ComponentError::Core(Error::Forbidden))),
            "{refused:?}: {outcome:?}"
        );
    }
    turned(&world, true, &by_key(&world, &first)).await?;
    Ok(())
}

#[sqlx::test]
async fn a_manager_is_no_administrator_and_no_agent_makes_a_key(db: PgPool) -> TestResult {
    let (world, _, root, first) = started(db).await?;
    let new = wanted("another", &Ability::ALL, &[]);
    let agent = acloud_base::Ctx::agent(root, Some(1), &world.cloud.iam);
    let nobodies = [
        by_key(&world, &first),
        By::Person(agent, Client::default()),
        By::System("test"),
    ];
    for by in &nobodies {
        let made = committed(&world.cloud, async |tx| make_key(tx, &new, by).await).await;
        assert!(matches!(made, Err(Error::Forbidden)));
        let ended = committed(&world.cloud, async |tx| {
            end_key(tx, first.id, "leaked", by).await
        })
        .await;
        assert!(matches!(ended, Err(Error::Forbidden)));
    }
    let mut c = world.cloud.connection().await?;
    let by = by_key(&world, &first);
    assert!(matches!(
        by.administering(&mut c).await,
        Err(Error::Forbidden)
    ));
    Ok(())
}

#[sqlx::test]
async fn an_emergency_stops_no_change_of_other_apps(db: PgPool) -> TestResult {
    let (world, chain, root, first) = started(db).await?;
    let (by, anna) = (by_key(&world, &first), world.cloud.by(root));
    taken(&world, &by, &["app", "base"]).await?;
    let unrelated = world.stage(spec("unrelated")).await?;
    let grant = acloud_apps::ComponentGrant {
        plugin: "base",
        capability: "acloud:platform/config",
        resource: None,
    };
    let with = [&chain.app, &chain.middle, &chain.base, &unrelated];
    let without = [&chain.app, &chain.middle, &chain.base];

    for emergency in [
        Withdraw::Connection(&chain.query),
        Withdraw::Permission(grant),
        Withdraw::App("base"),
    ] {
        committed(&world.cloud, async |tx| {
            stop(tx, emergency, "leaks", &anna).await
        })
        .await?;
        moved(&world, &with, &anna).await?;
        moved(&world, &without, &anna).await?;
    }
    Ok(())
}
