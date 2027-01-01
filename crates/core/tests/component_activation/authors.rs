use acloud_apps::authors::{AuthorAnswer, answer_author, question};
use acloud_apps::registries::{ReadIndex, add, keep_index};
use acloud_apps::{Author, ComponentArtifact, ComponentError, ComponentStaging, KeyChange};
use acloud_core::iam::By;
use acloud_core::testing::committed;
use serde_json::json;
use sqlx::PgPool;

use crate::backup::restored;
use crate::samples::{index, source};
use crate::support::{TestResult, World, world};
use crate::who_may::administrator;

const MAKER: &str = "maker";

struct Shop {
    world: World,
    root: i64,
}

fn key(letter: char) -> String {
    letter.to_string().repeat(64)
}

fn change(from: char, to: char, is_signed: bool) -> KeyChange {
    KeyChange {
        app: "app".to_owned(),
        from: key(from),
        to: key(to),
        is_signed,
    }
}

fn by(author: char) -> Author {
    Author {
        key: key(author),
        changes: Vec::new(),
    }
}

async fn stocked(db: PgPool) -> TestResult<Shop> {
    let world = world(db)?;
    world.trust(MAKER, true).await?;
    for id in ["source", "other"] {
        let mut registry = source();
        id.clone_into(&mut registry.id);
        committed(&world.cloud, async |tx| {
            add(tx, &registry, &By::System("test")).await
        })
        .await?;
    }
    let root = administrator(&world, "root").await?;
    world
        .store(format!("1.0.0{}", key('a')).into_bytes())
        .await?;
    let shop = Shop { world, root };
    shop.stage("1.0.0", Some(&by('a'))).await?;
    Ok(shop)
}

impl Shop {
    async fn stage(&self, version: &str, author: Option<&Author>) -> Result<(), ComponentError> {
        let who = author.map_or("", |author| &author.key);
        let digest = blake3::hash(format!("{version}{who}").as_bytes()).to_hex();
        let staging = ComponentStaging {
            artifact: ComponentArtifact {
                plugin_id: "app",
                version,
                digest: digest.as_str(),
                blob_hash: digest.as_str(),
                authority: MAKER,
            },
            manifest: &json!({ "name": "App" }),
            imports: &[],
            exports: &[],
            migrations: &[],
            files: &[],
            registry_id: Some("source"),
            author,
        };
        committed(&self.world.cloud, async |tx| {
            acloud_apps::stage(tx, &staging, &By::System("test"))
                .await
                .map(drop)
        })
        .await
    }

    async fn read(&self, registry: &str, changes: &[KeyChange]) -> Result<(), ComponentError> {
        let mut source = source();
        registry.clone_into(&mut source.id);
        let read = ReadIndex {
            key_changes: changes,
            ..index(None, &[])
        };
        committed(&self.world.cloud, async |tx| {
            keep_index(tx, &source, &read, &By::System("test")).await
        })
        .await
    }

    async fn answer(
        &self,
        (from, to): (char, char),
        accepts: bool,
        by: &By<'_>,
    ) -> Result<(), ComponentError> {
        let (old, new) = (key(from), key(to));
        let answer = AuthorAnswer {
            app: "app",
            old_key: &old,
            new_key: &new,
            accepts,
        };
        committed(&self.world.cloud, async |tx| {
            answer_author(tx, answer, by).await
        })
        .await
    }

    async fn is_asked(&self) -> TestResult<bool> {
        let mut c = self.world.cloud.connection().await?;
        Ok(question(&mut c, "app").await?.is_some())
    }

    async fn told(&self, kind: &str) -> TestResult<i64> {
        let told = "SELECT count(*) FROM suite_notifications WHERE kind = $1 AND user_id = $2";
        let told = sqlx::query_scalar(told).bind(kind).bind(self.root);
        Ok(told.fetch_one(&self.world.db).await?)
    }
}

fn is_by_another<T>(outcome: &Result<T, ComponentError>) -> bool {
    matches!(outcome, Err(ComponentError::OtherAuthor { plugin }) if plugin == "app")
}

fn is_by_a_former_key<T>(outcome: &Result<T, ComponentError>) -> bool {
    let said = outcome.as_ref().err().map(ToString::to_string);
    said.is_some_and(|said| said.contains("former key") && !said.contains("Delete"))
}

#[sqlx::test]
async fn a_signed_change_is_taken_over_once_and_told(db: PgPool) -> TestResult {
    let shop = stocked(db).await?;
    assert_eq!(shop.world.audited("admin.app.author").await?, 1);
    let changes = [change('b', 'c', true), change('a', 'b', true)];

    let (one, two) = tokio::join!(shop.read("source", &changes), shop.read("source", &changes));
    one.and(two)?;

    assert_eq!(shop.world.audited("admin.app.author_change").await?, 1);
    assert_eq!(shop.told("author_changed").await?, 1);
    for former in ['a', 'b'] {
        assert!(is_by_a_former_key(
            &shop.stage("2.0.0", Some(&by(former))).await
        ));
    }
    shop.stage("2.0.0", Some(&by('c'))).await?;
    Ok(())
}

#[sqlx::test]
async fn no_change_brings_a_former_key_back(db: PgPool) -> TestResult {
    let shop = stocked(db).await?;
    shop.read("source", &[change('a', 'b', true)]).await?;

    let back = [change('a', 'b', true), change('b', 'a', true)];
    shop.read("source", &back).await?;
    shop.read("source", &[change('b', 'a', false)]).await?;

    assert!(!shop.is_asked().await?);
    assert!(is_by_a_former_key(
        &shop.stage("2.0.0", Some(&by('a'))).await
    ));
    shop.stage("2.0.0", Some(&by('b'))).await?;
    Ok(())
}

#[sqlx::test]
async fn two_new_keys_at_once_are_told_once_and_change_nothing(db: PgPool) -> TestResult {
    let shop = stocked(db).await?;
    let both = [change('a', 'b', true), change('a', 'c', true)];

    for _ in 0..2 {
        shop.read("source", &both).await?;
    }

    assert_eq!(shop.told("author_disputed").await?, 1);
    assert_eq!(shop.told("author_changed").await?, 0);
    assert_eq!(shop.world.audited("admin.app.author_disputed").await?, 1);
    shop.stage("2.0.0", Some(&by('a'))).await?;
    Ok(())
}

#[sqlx::test]
async fn an_update_listed_after_the_change_still_names_the_former_key(db: PgPool) -> TestResult {
    let shop = stocked(db).await?;
    let behind = Author {
        changes: vec![change('a', 'b', true)],
        ..by('a')
    };
    assert!(is_by_a_former_key(
        &shop.stage("2.0.0", Some(&behind)).await
    ));
    Ok(())
}

#[sqlx::test]
async fn only_the_registry_of_an_app_names_keys_for_it(db: PgPool) -> TestResult {
    let shop = stocked(db).await?;

    shop.read("other", &[change('a', 'b', true)]).await?;
    shop.read("other", &[change('a', 'c', false)]).await?;

    assert!(!shop.is_asked().await?);
    shop.stage("2.0.0", Some(&by('a'))).await?;
    Ok(())
}

#[sqlx::test]
async fn a_change_that_was_missed_is_taken_with_the_update_and_told(db: PgPool) -> TestResult {
    let shop = stocked(db).await?;
    let update = Author {
        changes: vec![change('a', 'b', true), change('b', 'c', true)],
        ..by('c')
    };
    let unsigned = Author {
        changes: vec![change('a', 'c', false)],
        ..by('c')
    };

    assert!(is_by_another(&shop.stage("2.0.0", Some(&unsigned)).await));
    shop.stage("2.0.0", Some(&update)).await?;

    assert_eq!(shop.told("author_changed").await?, 1);
    assert!(is_by_a_former_key(
        &shop.stage("3.0.0", Some(&by('a'))).await
    ));
    Ok(())
}

#[sqlx::test]
async fn a_replaced_key_is_asked_once_and_only_a_person_answers(db: PgPool) -> TestResult {
    let shop = stocked(db).await?;
    let replaced = [change('a', 'b', false)];
    for _ in 0..2 {
        shop.read("source", &replaced).await?;
    }
    assert!(shop.is_asked().await?);
    assert_eq!(shop.told("author_question").await?, 1);
    assert_eq!(shop.world.audited("admin.app.author_question").await?, 1);
    assert!(is_by_another(&shop.stage("2.0.0", Some(&by('b'))).await));

    let person = shop.world.cloud.by(shop.root);
    assert!(
        shop.answer(('a', 'b'), true, &By::System("test"))
            .await
            .is_err()
    );
    assert!(shop.answer(('a', 'c'), true, &person).await.is_err());
    shop.answer(('a', 'b'), false, &person).await?;
    shop.read("source", &replaced).await?;
    assert_eq!(shop.told("author_question").await?, 1);
    assert!(is_by_another(&shop.stage("2.0.0", Some(&by('b'))).await));

    shop.answer(('a', 'b'), true, &person).await?;
    shop.read("source", &replaced).await?;
    assert!(!shop.is_asked().await?);
    assert_eq!(shop.world.audited("admin.app.author_decline").await?, 1);
    assert_eq!(shop.world.audited("admin.app.author_accept").await?, 1);
    shop.stage("2.0.0", Some(&by('b'))).await?;
    assert!(is_by_a_former_key(
        &shop.stage("3.0.0", Some(&by('a'))).await
    ));
    Ok(())
}

#[sqlx::test]
async fn a_backup_brings_the_author_and_the_former_keys_back(db: PgPool) -> TestResult {
    let shop = stocked(db).await?;
    shop.read("source", &[change('a', 'b', true)]).await?;
    shop.read("source", &[change('b', 'c', false)]).await?;

    let after = Shop {
        world: restored(&shop.world).await?,
        root: shop.root,
    };

    assert!(after.is_asked().await?);
    assert!(is_by_a_former_key(
        &after.stage("2.0.0", Some(&by('a'))).await
    ));
    for stranger in [None, Some(by('c'))] {
        let outcome = after.stage("2.0.0", stranger.as_ref()).await;
        assert!(is_by_another(&outcome), "{outcome:?}");
    }
    after.stage("2.0.0", Some(&by('b'))).await?;
    Ok(())
}
