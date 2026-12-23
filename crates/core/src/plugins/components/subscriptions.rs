use std::collections::BTreeMap;

use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Json;

use super::super::Plugins;
use super::audit::record;
use super::check_scope;
use super::error::ComponentError;
use super::generations::{bump_revision, lock_scope};
use super::refusals::{ComponentRefusal, decide};
use super::resolve::ArtifactRef;

const PLATFORM_EVENTS: [(&str, &str, &str); 9] = [
    (
        "file.changed",
        "Learn when a file you gave it changes",
        "Erfahren, wenn sich eine Datei ändert, die du ihr gegeben hast",
    ),
    (
        "file.removed",
        "Learn when a file you gave it is gone",
        "Erfahren, wenn eine Datei verschwindet, die du ihr gegeben hast",
    ),
    (
        "folder.withdrawn",
        "Learn when a folder is taken away from it",
        "Erfahren, wenn ihr ein Ordner entzogen wird",
    ),
    (
        "person.removed",
        "Learn when a person is removed",
        "Erfahren, wenn eine Person entfernt wird",
    ),
    (
        "group.removed",
        "Learn when a group is removed",
        "Erfahren, wenn eine Gruppe entfernt wird",
    ),
    (
        "mail.changed",
        "Learn when mail changes",
        "Erfahren, wenn sich E-Mails ändern",
    ),
    (
        "chat.changed",
        "Learn when your chats change",
        "Erfahren, wenn sich deine Chats ändern",
    ),
    (
        "collection.alarm",
        "Receives the reminders of all people",
        "Empfängt die Erinnerungen aller Personen",
    ),
    (
        "collection.changed",
        "Learn when a calendar or address book changes",
        "Erfahren, wenn sich ein Kalender oder Adressbuch ändert",
    ),
];

pub fn platform_event_sentence(name: &str, language: &str) -> Option<&'static str> {
    PLATFORM_EVENTS
        .iter()
        .find(|(known, _, _)| *known == name)
        .map(|(_, english, german)| if language == "de" { *german } else { *english })
}

const DECLARED: &str = include_str!("../../../sql/plugins/component_subscriptions.sql");

const APPROVE: &str = "INSERT INTO plugin_component_subscriptions
    (scope, consumer, consumer_digest, source, name)
    SELECT $1, a.plugin_id, a.digest, $4, $5 FROM plugin_component_artifacts a
    WHERE a.plugin_id = $2 AND a.digest = $3
      AND coalesce(a.manifest_json -> 'subscriptions', '[]')
          @> jsonb_build_array(jsonb_build_object('source', $4::text, 'name', $5::text))
    ON CONFLICT DO NOTHING";

const REVOKE: &str = "DELETE FROM plugin_component_subscriptions
    WHERE (scope, consumer, consumer_digest, source, name) = ($1, $2, $3, $4, $5)";

const DROP_WAITING: &str = "DELETE FROM plugin_work
    WHERE scope = $1 AND plugin_id = $2 AND kind = 'event' AND payload ->> 'source' = $3
      AND name = $4";

const IS_APPROVED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_subscriptions
    WHERE (scope, consumer, consumer_digest, source, name) = ($1, $2, $3, $4, $5))";

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ComponentSubscription {
    pub consumer: String,
    pub consumer_digest: String,
    pub source: String,
    pub name: String,
    pub approved: bool,
    #[sqlx(default)]
    pub text: Option<Json<BTreeMap<String, String>>>,
    #[sqlx(default)]
    pub sender: Option<String>,
    #[sqlx(default)]
    pub undeclared: bool,
}

pub(super) async fn declared_subscriptions(
    tx: &mut PgConnection,
    scope: &str,
    artifacts: &[ArtifactRef],
) -> crate::Result<Vec<ComponentSubscription>> {
    let (plugins, digests): (Vec<&str>, Vec<&str>) = artifacts
        .iter()
        .map(|one| (one.plugin.as_str(), one.digest.as_str()))
        .unzip();
    Ok(sqlx::query_as(DECLARED)
        .bind(scope)
        .bind(plugins)
        .bind(digests)
        .fetch_all(tx)
        .await?)
}

impl Plugins {
    pub async fn component_subscriptions(
        &self,
        scope: &str,
        artifacts: &[ArtifactRef],
    ) -> crate::Result<Vec<ComponentSubscription>> {
        let mut connection = self.db.acquire().await?;
        declared_subscriptions(&mut connection, scope, artifacts).await
    }

    pub async fn set_component_subscription(
        &self,
        scope: &str,
        subscription: &ComponentSubscription,
        actor: Option<i64>,
    ) -> Result<(), ComponentError> {
        check_scope(scope)?;
        let mut tx = crate::transactions::begin(&self.db).await?;
        lock_scope(&mut tx, scope).await?;
        let refusal = ComponentRefusal::event(
            &subscription.consumer,
            &subscription.source,
            &subscription.name,
        );
        decide(&mut tx, scope, &refusal, subscription.approved).await?;
        if change_on(&mut tx, scope, subscription, actor).await? {
            bump_revision(&mut tx, scope).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

pub(super) async fn change_on(
    tx: &mut PgConnection,
    scope: &str,
    subscription: &ComponentSubscription,
    actor: Option<i64>,
) -> Result<bool, ComponentError> {
    if !write(tx, scope, subscription).await? {
        return Ok(false);
    }
    let action = if subscription.approved {
        "component.approve_subscription"
    } else {
        "component.revoke_subscription"
    };
    let details = json!({
        "scope": scope, "source": subscription.source, "name": subscription.name,
        "consumer_digest": subscription.consumer_digest,
    });
    record(tx, actor, action, &subscription.consumer, details).await?;
    Ok(true)
}

pub(super) async fn replace_on(
    tx: &mut PgConnection,
    scope: &str,
    installed: &ArtifactRef,
    wanted: &[ComponentSubscription],
    actor: Option<i64>,
) -> Result<(), ComponentError> {
    let held = declared_subscriptions(tx, scope, std::slice::from_ref(installed)).await?;
    let is_wanted = |one: &ComponentSubscription| {
        wanted.iter().any(|other| {
            (
                &other.consumer,
                &other.consumer_digest,
                &other.source,
                &other.name,
            ) == (&one.consumer, &one.consumer_digest, &one.source, &one.name)
        })
    };
    for gone in held
        .into_iter()
        .filter(|one| one.approved && !is_wanted(one))
    {
        let revoked = ComponentSubscription {
            approved: false,
            ..gone
        };
        change_on(tx, scope, &revoked, actor).await?;
    }
    for one in wanted {
        let approved = ComponentSubscription {
            approved: true,
            ..one.clone()
        };
        change_on(tx, scope, &approved, actor).await?;
    }
    Ok(())
}

async fn run(
    tx: &mut PgConnection,
    statement: &'static str,
    scope: &str,
    one: &ComponentSubscription,
) -> crate::Result<u64> {
    let done = sqlx::query(statement)
        .bind(scope)
        .bind(&one.consumer)
        .bind(&one.consumer_digest)
        .bind(&one.source)
        .bind(&one.name)
        .execute(tx)
        .await?;
    Ok(done.rows_affected())
}

async fn write(
    tx: &mut PgConnection,
    scope: &str,
    one: &ComponentSubscription,
) -> Result<bool, ComponentError> {
    if !one.approved {
        let removed = run(tx, REVOKE, scope, one).await? != 0;
        sqlx::query(DROP_WAITING)
            .bind(scope)
            .bind(&one.consumer)
            .bind(&one.source)
            .bind(&one.name)
            .execute(tx)
            .await?;
        return Ok(removed);
    }
    if run(tx, APPROVE, scope, one).await? != 0 {
        return Ok(true);
    }
    let exists: bool = sqlx::query_scalar(IS_APPROVED)
        .bind(scope)
        .bind(&one.consumer)
        .bind(&one.consumer_digest)
        .bind(&one.source)
        .bind(&one.name)
        .fetch_one(tx)
        .await?;
    if exists {
        Ok(false)
    } else {
        Err(ComponentError::NotDeclared)
    }
}
