use std::time::Duration;

use acloud_apps::{
    ArtifactRef, Author, ComponentArtifact, ComponentError, ComponentStaging,
    ComponentSubscription, subscriptions,
};
use acloud_core::iam::By;
use acloud_core::testing::committed;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::samples::source;
use crate::support::{SCOPE, TestResult, World, spec, world};

const PATIENCE: Duration = Duration::from_secs(5);
const MAKER: &str = "maker";
const WRITTEN_BY_AN_INSTALL: &str = "LOCK TABLE plugins, plugin_claims, plugin_data_owners,
    plugin_author_keys, plugin_component_scopes, plugin_component_artifacts,
    plugin_component_publishers, plugin_component_authorities IN EXCLUSIVE MODE";

type Judged = Result<Vec<ComponentSubscription>, ComponentError>;

#[derive(Clone)]
struct Case {
    plugin: &'static str,
    version: &'static str,
    content: &'static str,
    authority: &'static str,
    manifest: Value,
    exports: Vec<String>,
    source: Option<&'static str>,
    author: Option<Author>,
}

fn case(plugin: &'static str, version: &'static str) -> Case {
    Case {
        plugin,
        version,
        content: version,
        authority: MAKER,
        manifest: json!({ "name": plugin }),
        exports: Vec::new(),
        source: None,
        author: None,
    }
}

impl Case {
    fn digest(&self) -> String {
        let content = format!("{}@{}", self.plugin, self.content);
        blake3::hash(content.as_bytes()).to_hex().to_string()
    }

    async fn judged(&self, world: &World) -> Judged {
        let by = By::System("test");
        let digest = self.digest();
        let staging = self.staging(&digest);
        let looking = acloud_apps::preview(&world.cloud.base, SCOPE, &staging, &by);
        let waited = tokio::time::timeout(PATIENCE, looking).await;
        waited.unwrap_or_else(|_| Err(acloud_base::Error::Busy.into()))
    }

    async fn staged(&self, world: &World) -> Result<(), ComponentError> {
        let by = By::System("test");
        let digest = self.digest();
        committed(&world.cloud, async |tx| {
            let staging = self.staging(&digest);
            acloud_apps::stage(tx, &staging, &by).await.map(drop)
        })
        .await
    }

    fn staging<'a>(&'a self, digest: &'a str) -> ComponentStaging<'a> {
        ComponentStaging {
            artifact: ComponentArtifact {
                plugin_id: self.plugin,
                version: self.version,
                digest,
                blob_hash: digest,
                authority: self.authority,
            },
            manifest: &self.manifest,
            imports: &[],
            exports: &self.exports,
            migrations: &[],
            files: &[],
            registry_id: self.source,
            author: self.author.as_ref(),
        }
    }
}

fn key(letter: &str) -> Option<Author> {
    Some(Author {
        key: letter.repeat(64),
        changes: Vec::new(),
    })
}

fn serves(path: &str) -> Value {
    json!({ "name": "App", "serves": [{ "path": path }] })
}

async fn stocked(db: PgPool) -> TestResult<World> {
    let world = world(db)?;
    world.trust(MAKER, true).await?;
    world.trust("other", true).await?;
    for id in ["source", "elsewhere"] {
        let mut registry = source();
        id.clone_into(&mut registry.id);
        committed(&world.cloud, async |tx| {
            acloud_apps::registries::add(tx, &registry, &By::System("test")).await
        })
        .await?;
    }
    for known in [
        Case {
            manifest: serves("/held/here"),
            source: Some("source"),
            ..case("known", "1.0.0")
        },
        Case {
            author: key("a"),
            ..case("signed", "1.0.0")
        },
        case("removed", "1.0.0"),
        Case {
            author: key("a"),
            ..case("signed_and_removed", "1.0.0")
        },
    ] {
        known.staged(&world).await?;
    }
    for gone in ["removed", "signed_and_removed"] {
        world.uninstall(gone).await?;
    }
    sqlx::query(
        "INSERT INTO plugins (id, version, runtime, manifest_json, installed_at, updated_at)
         VALUES ('inside', '1', 'builtin', '{}', 0, 0)",
    )
    .execute(&world.db)
    .await?;
    Ok(world)
}

fn refused_for_its_maker() -> Vec<(&'static str, Case)> {
    let known = Case {
        source: Some("source"),
        ..case("known", "2.0.0")
    };
    vec![
        (
            "AdmissionRefused",
            Case {
                authority: "nobody",
                ..case("new", "1.0.0")
            },
        ),
        ("AdmissionRefused", case("inside", "1.0.0")),
        (
            "ForeignPublisher",
            Case {
                authority: "other",
                ..known.clone()
            },
        ),
        (
            "OtherSource",
            Case {
                source: Some("elsewhere"),
                ..known.clone()
            },
        ),
        (
            "OtherSource",
            Case {
                source: None,
                ..known
            },
        ),
        (
            "LeftData",
            Case {
                authority: "other",
                ..case("removed", "2.0.0")
            },
        ),
        (
            "OtherAuthor",
            Case {
                author: key("b"),
                ..case("signed", "2.0.0")
            },
        ),
        ("OtherAuthor", case("signed", "2.0.0")),
        (
            "LeftByOtherAuthor",
            Case {
                author: key("b"),
                ..case("signed_and_removed", "2.0.0")
            },
        ),
    ]
}

fn refused_for_itself() -> Vec<(&'static str, Case)> {
    let named = |manifest: Value| Case {
        manifest,
        ..case("new", "1.0.0")
    };
    vec![
        ("Claimed", named(serves("/held"))),
        (
            "interfaces",
            Case {
                exports: vec!["nonsense".to_owned()],
                ..case("new", "1.0.0")
            },
        ),
        ("webhooks", named(json!({ "webhooks": { "push": {} } }))),
        ("servers", named(json!({ "servers": { "mail": {} } }))),
    ]
}

#[sqlx::test]
async fn the_page_of_an_offer_says_what_the_install_says(db: PgPool) -> TestResult {
    let world = stocked(db).await?;
    for (reason, case) in refused_for_its_maker()
        .into_iter()
        .chain(refused_for_itself())
    {
        let page = format!("{:?}", case.judged(&world).await.map(drop));
        let install = format!("{:?}", case.staged(&world).await);
        assert!(install.contains(reason), "{reason}: {install}");
        assert_eq!(page, install, "{reason}");
    }
    for case in [case("new", "1.0.0"), case("removed", "2.0.0")] {
        case.judged(&world).await?;
        case.staged(&world).await?;
    }
    Ok(())
}

#[sqlx::test]
async fn the_page_knows_a_version_it_has_and_one_that_is_taken(db: PgPool) -> TestResult {
    let world = stocked(db).await?;
    let same = Case {
        author: key("a"),
        ..case("signed", "1.0.0")
    };
    let other_content = Case {
        content: "other",
        ..same.clone()
    };
    let other_authority = Case {
        authority: "other",
        ..same.clone()
    };

    same.judged(&world).await?;
    for taken in [other_content, other_authority] {
        let outcome = taken.judged(&world).await;
        assert!(
            matches!(outcome, Err(ComponentError::AdmissionRefused)),
            "{outcome:?}"
        );
    }
    Ok(())
}

#[sqlx::test]
async fn pages_of_offers_open_beside_an_install_and_beside_each_other(db: PgPool) -> TestResult {
    let world = stocked(db).await?;
    let live = world.stage(spec("live")).await?;
    world.activate(&[&live]).await?;
    let mut installing = world.db.begin().await?;
    sqlx::query(WRITTEN_BY_AN_INSTALL)
        .execute(&mut *installing)
        .await?;

    let (one, two) = (case("one", "1.0.0"), case("two", "1.0.0"));
    let (one, two) = tokio::join!(one.judged(&world), two.judged(&world));

    one.and(two)?;
    installing.rollback().await?;
    Ok(())
}

#[sqlx::test]
async fn the_page_lists_what_the_app_will_hear_and_who_will_hear_it(db: PgPool) -> TestResult {
    let world = stocked(db).await?;
    let hearer = world
        .stage(spec("hearer").manifest(json!({
            "subscriptions": [{ "source": "sender", "name": "sent" }]
        })))
        .await?;
    world.activate(&[&hearer]).await?;
    let sender = Case {
        manifest: json!({
            "name": "Sender",
            "events": [{ "name": "sent", "text": { "en": "Something was sent" } }],
            "subscriptions": [
                { "source": "platform", "name": "file.changed" },
                { "source": "sender", "name": "sent" },
            ],
        }),
        ..case("sender", "1.0.0")
    };

    let before = sender.judged(&world).await?;

    sender.staged(&world).await?;
    let members = [hearer, ArtifactRef::new("sender", sender.digest())];
    let after = subscriptions(&mut *world.cloud.connection().await?, SCOPE, &members).await?;
    assert_eq!(before.len(), 3);
    assert_eq!(before, after);
    assert_eq!(sender.judged(&world).await?, after);
    Ok(())
}
