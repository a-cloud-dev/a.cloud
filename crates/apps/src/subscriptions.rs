use acloud_base::Tx;
use acloud_people::{Administrator, By};
use std::collections::BTreeMap;

use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Json;

use super::artifacts::ComponentStaging;
use super::check_scope;
use super::door::{Entered, enter};
use super::error::ComponentError;
use super::generations::{bump_revision, lock_scope};
use super::resolve::ArtifactRef;
use acloud_rights::audit::record_by;
use acloud_rights::{EventChoice, decide_event, refusals};

const PLATFORM_EVENTS: [(&str, &str, &str); 8] = [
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
        "reads.changed",
        "Learn when files it may read change",
        "Erfahren, wenn sich Dateien ändern, die sie lesen darf",
    ),
    (
        "reading.ended",
        "Learn when a person takes reading back",
        "Erfahren, wenn jemand das Lesen zurücknimmt",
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
        "group.changed",
        "Learn when someone joins or leaves a group",
        "Erfahren, wenn jemand einer Gruppe beitritt oder sie verlässt",
    ),
];

pub fn platform_event_sentence(name: &str, language: &str) -> Option<&'static str> {
    PLATFORM_EVENTS
        .iter()
        .find(|(known, _, _)| *known == name)
        .map(|(_, english, german)| if language == "de" { *german } else { *english })
}

const DECLARED: &str = include_str!("../sql/component_subscriptions.sql");

const APPROVE: &str = "INSERT INTO plugin_component_subscriptions
    (scope, consumer, consumer_digest, source, name)
    SELECT $1, a.plugin_id, a.digest, $4, $5 FROM plugin_component_artifacts a
    WHERE a.plugin_id = $2 AND a.digest = $3
      AND coalesce(a.manifest_json -> 'subscriptions', '[]')
          @> jsonb_build_array(jsonb_build_object('source', $4::text, 'name', $5::text))
    ON CONFLICT DO NOTHING";

const REVOKE: &str = "DELETE FROM plugin_component_subscriptions
    WHERE (scope, consumer, consumer_digest, source, name) = ($1, $2, $3, $4, $5)";

const FORGET_WAITING: &str = "SELECT plugin_work_forget_event($1, $2, $3, $4)";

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

impl ComponentSubscription {
    fn choice(&self) -> EventChoice<'_> {
        EventChoice {
            consumer: &self.consumer,
            consumer_digest: &self.consumer_digest,
            source: &self.source,
            name: &self.name,
            is_allowed: self.approved,
        }
    }
}

pub async fn hear(
    tx: &mut Tx,
    scope: &str,
    subscription: &ComponentSubscription,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    check_scope(scope)?;
    let c = tx.conn().await?;
    let entered = enter(c, &subscription.consumer, by).await?;
    if subscription.approved {
        entered.require_approval(|| subscription.name.clone())?;
    }
    hear_on(c, scope, subscription, entered.by).await
}

pub(super) async fn hear_on(
    c: &mut PgConnection,
    scope: &str,
    subscription: &ComponentSubscription,
    by: Administrator<'_>,
) -> Result<(), ComponentError> {
    lock_scope(c, scope).await?;
    let refused = refusals(c, scope).await?;
    let has_changed = write(c, scope, subscription).await?;
    decide_event(c, scope, &subscription.choice(), has_changed, by).await?;
    if has_changed || refusals(c, scope).await? != refused {
        bump_revision(c, scope).await?;
    }
    Ok(())
}

pub async fn subscriptions(
    tx: &mut PgConnection,
    scope: &str,
    artifacts: &[ArtifactRef],
) -> acloud_base::Result<Vec<ComponentSubscription>> {
    subscriptions_with(tx, scope, artifacts, None).await
}

pub(super) async fn subscriptions_with(
    tx: &mut PgConnection,
    scope: &str,
    artifacts: &[ArtifactRef],
    offered: Option<&ComponentStaging<'_>>,
) -> acloud_base::Result<Vec<ComponentSubscription>> {
    let (plugins, digests): (Vec<&str>, Vec<&str>) = artifacts
        .iter()
        .map(|one| (one.plugin.as_str(), one.digest.as_str()))
        .unzip();
    Ok(sqlx::query_as(DECLARED)
        .bind(scope)
        .bind(plugins)
        .bind(digests)
        .bind(offered.map(|one| one.artifact.plugin_id))
        .bind(offered.map(|one| one.artifact.digest))
        .bind(offered.map(|one| one.manifest))
        .fetch_all(tx)
        .await?)
}

pub(super) async fn change_on(
    tx: &mut PgConnection,
    scope: &str,
    subscription: &ComponentSubscription,
    by: Administrator<'_>,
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
    record_by(tx, by, action, &subscription.consumer, details).await?;
    Ok(true)
}

pub(super) async fn replace_on(
    tx: &mut PgConnection,
    scope: &str,
    installed: &ArtifactRef,
    (wanted, heard): (&[ComponentSubscription], &[ComponentSubscription]),
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    let held = subscriptions(tx, scope, std::slice::from_ref(installed)).await?;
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
        change_on(tx, scope, &revoked, entered.by).await?;
    }
    for one in wanted {
        let approved = ComponentSubscription {
            approved: true,
            ..one.clone()
        };
        let is_new = write(tx, scope, &approved).await?;
        if is_new && approved.consumer != installed.plugin {
            entered.require(tx, [approved.consumer.as_str()]).await?;
        }
        let is_heard = heard.iter().any(|known| {
            (&known.consumer, &known.source, &known.name) == (&one.consumer, &one.source, &one.name)
        });
        if !is_heard {
            entered.require_approval(|| approved.name.clone())?;
        }
        decide_event(tx, scope, &approved.choice(), is_new, entered.by).await?;
    }
    Ok(())
}

async fn run(
    tx: &mut PgConnection,
    statement: &'static str,
    scope: &str,
    one: &ComponentSubscription,
) -> acloud_base::Result<u64> {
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
        sqlx::query(FORGET_WAITING)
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
