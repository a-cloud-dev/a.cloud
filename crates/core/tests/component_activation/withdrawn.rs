use std::collections::BTreeMap;

use acloud_apps::registries::{add, keep_index};
use acloud_apps::withdrawals::{Withdrawal, in_effect, overrule};
use acloud_apps::{ArtifactRef, ComponentError, ComponentSet, Cutover, Expected, To, switch_set};
use acloud_core::iam::By;
use acloud_core::testing::committed;
use sqlx::PgPool;

use crate::earlier::{edition, is_reachable};
use crate::samples::{index, source};
use crate::support::{SCOPE, TestResult, World, world};
use crate::who_may::administrator;

struct Shop {
    world: World,
    first: ArtifactRef,
    second: ArtifactRef,
    third: ArtifactRef,
    root: i64,
}

fn withdrawal(version: Option<&str>, stops: bool) -> Withdrawal {
    Withdrawal {
        app: "app".to_owned(),
        version: version.map(str::to_owned),
        stops,
        reasons: BTreeMap::from([("en".to_owned(), "It loses mail.".to_owned())]),
    }
}

async fn shop(db: PgPool) -> TestResult<Shop> {
    let world = world(db)?;
    let by = By::System("test");
    for id in ["source", "other"] {
        let mut registry = source();
        id.clone_into(&mut registry.id);
        committed(&world.cloud, async |tx| add(tx, &registry, &by).await).await?;
    }
    let first = edition(&world, "1.0.0").await?;
    let second = edition(&world, "2.0.0").await?;
    let third = edition(&world, "3.0.0").await?;
    sqlx::query("UPDATE plugins SET source_registry_id = 'source' WHERE id = 'app'")
        .execute(&world.db)
        .await?;
    let root = administrator(&world, "root").await?;
    Ok(Shop {
        world,
        first,
        second,
        third,
        root,
    })
}

impl Shop {
    async fn read(&self, registry: &str, listed: &[Withdrawal]) -> Result<(), ComponentError> {
        let mut source = source();
        registry.clone_into(&mut source.id);
        let by = By::System("test");
        committed(&self.world.cloud, async |tx| {
            keep_index(tx, &source, &index(None, listed), &by).await
        })
        .await
    }

    async fn is_on(&self) -> TestResult<bool> {
        let on = sqlx::query_scalar("SELECT enabled FROM plugins WHERE id = 'app'");
        Ok(on.fetch_one(&self.world.db).await?)
    }

    async fn applied(&self) -> Result<(), ComponentError> {
        let mut connection = self.world.cloud.connection().await?;
        let standing = acloud_apps::standing(&mut connection, SCOPE).await?;
        drop(connection);
        let on = ["app".to_owned()];
        let set = ComponentSet {
            scope: SCOPE,
            expected_revision: standing.revision,
            named: &[],
            installs: &[],
            on: &on,
            off: &[],
            removed: &[],
        };
        let by = By::System("test");
        let done = committed(&self.world.cloud, async |tx| {
            switch_set(tx, &set, &by).await
        });
        done.await.map(drop)
    }

    async fn overrule(&self, version: &str) -> Result<(), ComponentError> {
        let by = self.world.cloud.by(self.root);
        committed(&self.world.cloud, async |tx| {
            overrule(tx, ("app", version), &by).await
        })
        .await
    }

    async fn told(&self, kind: &str) -> TestResult<i64> {
        let told = "SELECT count(*) FROM suite_notifications WHERE kind = $1 AND user_id = $2";
        let told = sqlx::query_scalar(told).bind(kind).bind(self.root);
        Ok(told.fetch_one(&self.world.db).await?)
    }
}

fn is_withdrawn<T>(outcome: &Result<T, ComponentError>) -> bool {
    matches!(outcome, Err(ComponentError::Withdrawn { plugin }) if plugin == "app")
}

#[sqlx::test]
async fn a_stopped_version_goes_off_and_starts_only_after_a_person_overrules(
    db: PgPool,
) -> TestResult {
    let shop = shop(db).await?;
    shop.world.activate(&[&shop.first]).await?;
    let stop = [withdrawal(Some("1.0.0"), true)];

    shop.read("source", &stop).await?;

    assert!(!shop.is_on().await?);
    assert_eq!(shop.told("app_stopped").await?, 1);
    assert_eq!(shop.world.audited("admin.app.withdrawn").await?, 1);
    assert!(is_withdrawn(&shop.world.turn("app", true).await));
    let by_system = committed(&shop.world.cloud, async |tx| {
        overrule(tx, ("app", "1.0.0"), &By::System("test")).await
    });
    assert!(by_system.await.is_err());
    shop.overrule("2.0.0").await?;
    assert!(is_withdrawn(&shop.world.turn("app", true).await));

    shop.overrule("1.0.0").await?;
    shop.world.turn("app", true).await?;
    shop.read("source", &stop).await?;

    assert!(shop.is_on().await?);
    assert_eq!(shop.told("app_stopped").await?, 1);
    assert_eq!(shop.world.audited("admin.app.overrule").await?, 1);
    Ok(())
}

#[sqlx::test]
async fn a_warning_tells_the_administrators_and_stops_nothing(db: PgPool) -> TestResult {
    let shop = shop(db).await?;
    shop.world.activate(&[&shop.first]).await?;
    let warning = [withdrawal(None, false)];

    shop.read("source", &warning).await?;
    shop.read("source", &warning).await?;

    assert!(shop.is_on().await?);
    assert_eq!(shop.told("app_withdrawn").await?, 1);
    shop.world.turn("app", false).await?;
    shop.world.turn("app", true).await?;

    shop.read("source", &[withdrawal(None, true)]).await?;
    assert!(!shop.is_on().await?);
    Ok(())
}

#[sqlx::test]
async fn only_the_registry_an_app_came_from_withdraws_it(db: PgPool) -> TestResult {
    let shop = shop(db).await?;
    shop.world.activate(&[&shop.first]).await?;

    shop.read("other", &[withdrawal(None, true)]).await?;

    assert!(shop.is_on().await?);
    assert_eq!(shop.told("app_stopped").await?, 0);
    shop.world.activate(&[&shop.second]).await?;
    Ok(())
}

#[sqlx::test]
async fn an_app_that_was_off_already_stays_off_and_asks(db: PgPool) -> TestResult {
    let shop = shop(db).await?;
    shop.world.activate(&[&shop.first]).await?;
    shop.world.turn("app", false).await?;

    shop.read("source", &[withdrawal(None, true)]).await?;

    assert!(!shop.is_on().await?);
    assert!(is_withdrawn(&shop.world.turn("app", true).await));
    Ok(())
}

#[sqlx::test]
async fn a_withdrawal_that_is_lifted_asks_no_more_and_counts_again_when_it_returns(
    db: PgPool,
) -> TestResult {
    let shop = shop(db).await?;
    shop.world.activate(&[&shop.first]).await?;
    let stop = [withdrawal(Some("1.0.0"), true)];
    shop.read("source", &stop).await?;
    shop.overrule("1.0.0").await?;

    shop.read("source", &[]).await?;
    shop.world.turn("app", true).await?;
    assert!(
        in_effect(&mut *shop.world.cloud.connection().await?, "app")
            .await?
            .is_none()
    );
    shop.read("source", &stop).await?;

    assert!(!shop.is_on().await?);
    assert_eq!(shop.told("app_stopped").await?, 2);
    Ok(())
}

#[sqlx::test]
async fn a_withdrawn_version_is_neither_put_in_place_nor_gone_back_to(db: PgPool) -> TestResult {
    let shop = shop(db).await?;
    let first = shop.world.activate(&[&shop.first]).await?;
    shop.world.activate(&[&shop.second]).await?;
    for stops in [false, true] {
        shop.read("source", &[withdrawal(Some("1.0.0"), stops)])
            .await?;

        assert!(shop.is_on().await?, "the second version runs");
        assert!(is_withdrawn(&shop.world.activate(&[&shop.first]).await));
        let back = To::Generation(first.generation);
        let back = shop
            .world
            .switch(SCOPE, back, Expected::Current, Cutover::Drain);
        assert!(is_withdrawn(&back.await));
    }
    shop.world.activate(&[&shop.second]).await?;
    Ok(())
}

#[sqlx::test]
async fn a_stop_and_an_update_at_the_same_moment_never_leave_the_version_running(
    db: PgPool,
) -> TestResult {
    let shop = shop(db).await?;
    shop.world.activate(&[&shop.first]).await?;
    let stop = [withdrawal(Some("2.0.0"), true)];
    for round in 0..10 {
        shop.read("source", &[]).await?;
        shop.world.activate(&[&shop.first]).await?;
        shop.world.turn("app", true).await?;
        let second = [shop.second.clone()];
        let to = To::Releases(&second);

        let (updated, read) = if round % 2 == 0 {
            tokio::join!(
                shop.world
                    .switch(SCOPE, to, Expected::Current, Cutover::Drain),
                shop.read("source", &stop)
            )
        } else {
            let (read, updated) = tokio::join!(
                shop.read("source", &stop),
                shop.world
                    .switch(SCOPE, to, Expected::Current, Cutover::Drain)
            );
            (updated, read)
        };

        read?;
        assert!(updated.is_ok() || is_withdrawn(&updated));
        assert_eq!(shop.is_on().await?, updated.is_err(), "round {round}");
    }
    Ok(())
}

#[sqlx::test]
async fn a_stop_and_switching_on_at_the_same_moment_leave_the_app_off(db: PgPool) -> TestResult {
    let shop = shop(db).await?;
    shop.world.activate(&[&shop.first]).await?;
    let stop = [withdrawal(None, true)];
    for round in 0..10 {
        shop.read("source", &[]).await?;
        shop.world.turn("app", false).await?;

        let (on, read) = tokio::join!(shop.world.turn("app", true), shop.read("source", &stop));

        read?;
        assert!(on.is_ok() || is_withdrawn(&on));
        assert!(!shop.is_on().await?, "round {round}");
    }
    Ok(())
}

#[sqlx::test]
async fn a_stop_ends_the_pages_of_the_earlier_version_it_names_and_a_warning_ends_none(
    db: PgPool,
) -> TestResult {
    let shop = shop(db).await?;
    for version in [&shop.first, &shop.second, &shop.third] {
        shop.world.activate(&[version]).await?;
    }
    for (stops, expected) in [(false, [true, true]), (true, [false, true])] {
        shop.read("source", &[withdrawal(Some("1.0.0"), stops)])
            .await?;

        let first = is_reachable(&shop.world, &shop.first).await?;
        let second = is_reachable(&shop.world, &shop.second).await?;
        assert_eq!([first, second], expected, "stops: {stops}");
        assert!(shop.is_on().await?, "the newest version runs");
    }
    shop.read("source", &[]).await?;
    assert!(is_reachable(&shop.world, &shop.first).await?);
    Ok(())
}

#[sqlx::test]
async fn an_overruled_version_keeps_its_pages_after_the_next_update(db: PgPool) -> TestResult {
    let shop = shop(db).await?;
    shop.world.activate(&[&shop.first]).await?;
    shop.read("source", &[withdrawal(Some("1.0.0"), true)])
        .await?;
    shop.overrule("1.0.0").await?;
    shop.world.turn("app", true).await?;

    shop.world.activate(&[&shop.second]).await?;

    assert!(is_reachable(&shop.world, &shop.first).await?);
    Ok(())
}

#[sqlx::test]
async fn a_decision_ends_when_the_reason_changes(db: PgPool) -> TestResult {
    let shop = shop(db).await?;
    shop.world.activate(&[&shop.first]).await?;
    let because = |version: Option<&str>, reason: &str| Withdrawal {
        reasons: BTreeMap::from([("en".to_owned(), reason.to_owned())]),
        ..withdrawal(version, true)
    };
    let every = because(None, "It loses mail.");
    shop.read("source", std::slice::from_ref(&every)).await?;
    shop.overrule("1.0.0").await?;
    shop.world.turn("app", true).await?;
    shop.read("source", std::slice::from_ref(&every)).await?;
    assert!(shop.is_on().await?, "the same reason asks no more");

    let worse = because(Some("1.0.0"), "It sends mail to strangers.");
    for (listed, stopped) in [
        (vec![every.clone(), worse], 2),
        (vec![because(None, "It deletes files.")], 3),
    ] {
        shop.read("source", &listed).await?;

        assert!(!shop.is_on().await?);
        assert_eq!(shop.told("app_stopped").await?, stopped);
        assert!(is_withdrawn(&shop.world.turn("app", true).await));
        shop.overrule("1.0.0").await?;
        shop.world.turn("app", true).await?;
    }
    Ok(())
}

#[sqlx::test]
async fn a_set_that_turns_a_stopped_app_on_loses_against_the_stop(db: PgPool) -> TestResult {
    let shop = shop(db).await?;
    shop.world.activate(&[&shop.first]).await?;
    let stop = [withdrawal(None, true)];
    for round in 0..10 {
        shop.read("source", &[]).await?;
        shop.world.turn("app", false).await?;

        let (on, read) = tokio::join!(shop.applied(), shop.read("source", &stop));

        read?;
        assert!(on.is_ok() || is_withdrawn(&on), "round {round}: {on:?}");
        assert!(!shop.is_on().await?, "round {round}");
        assert!(is_withdrawn(&shop.applied().await), "round {round}");
        assert!(!shop.is_on().await?, "round {round}");
    }
    shop.overrule("1.0.0").await?;
    shop.applied().await?;
    assert!(shop.is_on().await?);
    Ok(())
}
