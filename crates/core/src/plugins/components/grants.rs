use serde_json::json;
use sqlx::PgConnection;

use crate::secret::unix_now;

use super::super::Plugins;
use super::audit::record;
use super::check_scope;
use super::error::ComponentError;
use super::generations::lock_scope;

pub const SERVICE_IDENTITY_CAPABILITY: &str = "service-identity";

struct Capability {
    name: &'static str,
    english: (&'static str, &'static str),
    german: (&'static str, &'static str),
}

const fn declared(
    name: &'static str,
    english: (&'static str, &'static str),
    german: (&'static str, &'static str),
) -> Capability {
    Capability {
        name,
        english,
        german,
    }
}

const CAPABILITIES: [Capability; 10] = [
    declared(
        "http",
        (
            "Connect to {host}",
            "Exchanges data with this address outside your server",
        ),
        (
            "Mit {host} verbinden",
            "Tauscht Daten mit dieser Adresse außerhalb deines Servers aus",
        ),
    ),
    declared(
        "files:read",
        ("Read your files", "To open and show their content"),
        (
            "Deine Dateien lesen",
            "Um ihren Inhalt zu öffnen und anzuzeigen",
        ),
    ),
    declared(
        "files:write",
        ("Create and change files", "To save your work"),
        ("Dateien anlegen und ändern", "Um deine Arbeit zu speichern"),
    ),
    declared(
        "users:read",
        (
            "Find people by name",
            "For example to assign or mention them",
        ),
        (
            "Personen beim Namen finden",
            "Zum Beispiel um sie zuzuweisen oder zu erwähnen",
        ),
    ),
    declared(
        "mail:send",
        ("Send e-mail", "Messages go out through your server"),
        (
            "E-Mails senden",
            "Die Nachrichten gehen über deinen Server hinaus",
        ),
    ),
    declared(
        "events:emit",
        (
            "Tell other apps when something happens",
            "So they can react to it",
        ),
        (
            "Anderen Apps Bescheid geben, wenn etwas passiert",
            "Damit sie darauf reagieren können",
        ),
    ),
    declared(
        "entity:links",
        (
            "Link entries to each other",
            "For example a file with a task",
        ),
        (
            "Einträge miteinander verknüpfen",
            "Zum Beispiel eine Datei mit einer Aufgabe",
        ),
    ),
    declared(
        "storage:kv",
        ("Remember its own settings", "Kept on your server"),
        (
            "Eigene Einstellungen speichern",
            "Bleiben auf deinem Server",
        ),
    ),
    declared(
        "storage:collections",
        ("Store its own content", "Kept on your server"),
        ("Eigene Inhalte speichern", "Bleiben auf deinem Server"),
    ),
    declared(
        SERVICE_IDENTITY_CAPABILITY,
        (
            "Act under its own name",
            "Works even when nobody is signed in",
        ),
        (
            "Unter eigenem Namen handeln",
            "Arbeitet auch, wenn niemand angemeldet ist",
        ),
    ),
];

pub const KNOWN_CAPABILITIES: [&str; CAPABILITIES.len()] = names();

const fn names() -> [&'static str; CAPABILITIES.len()] {
    let mut all = [""; CAPABILITIES.len()];
    let mut index = 0;
    while index < all.len() {
        all[index] = CAPABILITIES[index].name;
        index += 1;
    }
    all
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilitySentence {
    pub title: String,
    pub hint: String,
}

pub fn capability_sentence(
    capability: &str,
    resource: Option<&str>,
    language: &str,
) -> CapabilitySentence {
    let is_german = language == "de";
    let found = CAPABILITIES.iter().find(|known| known.name == capability);
    let (title, hint) = match found {
        Some(known) if is_german => known.german,
        Some(known) => known.english,
        None if is_german => (
            "Eine weitere Berechtigung nutzen ({name})",
            "Dieser Server hat dafür keine Beschreibung",
        ),
        None => (
            "Use an extra permission ({name})",
            "This server has no description for it",
        ),
    };
    CapabilitySentence {
        title: title
            .replace("{host}", resource.unwrap_or_default())
            .replace("{name}", capability),
        hint: hint.to_owned(),
    }
}

pub fn is_known_capability(capability: &str) -> bool {
    KNOWN_CAPABILITIES.contains(&capability)
}

const DECLARES: &str = include_str!("../../../sql/plugins/component_declares_capability.sql");
const ALLOWS: &str = include_str!("../../../sql/plugins/component_capability.sql");

#[derive(Clone, Copy)]
pub struct ComponentGrant<'a> {
    pub scope: &'a str,
    pub plugin: &'a str,
    pub capability: &'a str,
    pub resource: Option<&'a str>,
}

impl ComponentGrant<'_> {
    fn stored_resource(&self) -> crate::Result<&str> {
        match self.resource {
            Some("") => Err(crate::Error::invalid("resource", "use none, not empty")),
            resource => Ok(resource.unwrap_or_default()),
        }
    }

    fn details(&self) -> serde_json::Value {
        json!({"scope": self.scope, "capability": self.capability, "resource": self.resource})
    }
}

impl Plugins {
    pub async fn grant_component_capability(
        &self,
        grant: &ComponentGrant<'_>,
        digest: &str,
        actor: Option<i64>,
    ) -> Result<(), ComponentError> {
        check_scope(grant.scope)?;
        let mut tx = self.db.begin().await?;
        lock_scope(&mut tx, grant.scope).await?;
        grant_on(&mut tx, grant, digest, actor).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn revoke_component_capability(
        &self,
        grant: &ComponentGrant<'_>,
        actor: Option<i64>,
    ) -> Result<(), ComponentError> {
        let resource = grant.stored_resource()?;
        let mut tx = self.db.begin().await?;
        let removed = sqlx::query(
            "DELETE FROM plugin_component_grants
             WHERE (scope, plugin_id, capability, resource) = ($1, $2, $3, $4)",
        )
        .bind(grant.scope)
        .bind(grant.plugin)
        .bind(grant.capability)
        .bind(resource)
        .execute(&mut *tx)
        .await?
        .rows_affected()
            != 0;
        if removed {
            record(
                &mut tx,
                actor,
                "component.revoke_grant",
                grant.plugin,
                grant.details(),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn component_capability(
        &self,
        scope: &str,
        generation: i64,
        plugin: &str,
        capability: &str,
        resource: Option<&str>,
    ) -> crate::Result<bool> {
        if !is_known_capability(capability) {
            return Ok(false);
        }
        Ok(sqlx::query_scalar(ALLOWS)
            .bind(scope)
            .bind(generation)
            .bind(plugin)
            .bind(capability)
            .bind(resource.unwrap_or_default())
            .fetch_one(&self.db)
            .await?)
    }
}

pub(super) async fn grant_on(
    tx: &mut PgConnection,
    grant: &ComponentGrant<'_>,
    digest: &str,
    actor: Option<i64>,
) -> Result<(), ComponentError> {
    if !is_known_capability(grant.capability) {
        return Err(ComponentError::UnsupportedCapability {
            capability: grant.capability.to_owned(),
        });
    }
    let resource = grant.stored_resource()?;
    let is_declared: bool = sqlx::query_scalar(DECLARES)
        .bind(grant.plugin)
        .bind(digest)
        .bind(grant.capability)
        .bind(resource)
        .fetch_one(&mut *tx)
        .await?;
    if !is_declared {
        return Err(ComponentError::NotDeclared);
    }
    let added = sqlx::query(
        "INSERT INTO plugin_component_grants
         (scope, plugin_id, capability, resource, granted_by, granted_at)
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING",
    )
    .bind(grant.scope)
    .bind(grant.plugin)
    .bind(grant.capability)
    .bind(resource)
    .bind(actor)
    .bind(unix_now())
    .execute(&mut *tx)
    .await?
    .rows_affected()
        != 0;
    if added {
        record(tx, actor, "component.grant", grant.plugin, grant.details()).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{KNOWN_CAPABILITIES, capability_sentence};

    #[test]
    fn every_capability_is_said_in_words_in_both_languages() {
        for capability in KNOWN_CAPABILITIES {
            for language in ["en", "de"] {
                let said = capability_sentence(capability, Some("api.example.org"), language);
                assert!(!said.title.contains(capability), "{said:?}");
                assert!(
                    !said.title.contains('{') && !said.hint.is_empty(),
                    "{said:?}"
                );
            }
        }
        let address = capability_sentence("http", Some("api.example.org"), "de");
        assert!(address.title.contains("api.example.org"));
        let unknown = capability_sentence("clock:set", None, "de");
        assert!(unknown.title.contains("(clock:set)"));
    }
}
