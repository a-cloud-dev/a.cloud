use acloud_people::{Administrator, By};
use serde_json::json;
use sqlx::PgConnection;

use crate::secret::unix_now;
use acloud_base::rights::commit_rights;

use super::super::Permissions;
use super::audit::record;
use super::capabilities::CAPABILITIES;
use super::check_scope;
use super::error::ComponentError;
use super::generations::lock_scope;
use super::outgoing::SOMEWHERE;
use super::ports::{require_free_port, taken_back_with};
use super::refusals::{ComponentRefusal, decide};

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
    let whole = resource.unwrap_or_default();
    let (host, port) = match whole.rsplit_once(':') {
        Some(parts) if capability == SOMEWHERE => parts,
        _ => (whole, whole),
    };
    CapabilitySentence {
        title: title
            .replace("{host}", host)
            .replace("{port}", port)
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

    fn refusal(&self) -> ComponentRefusal {
        ComponentRefusal::permission(self.plugin, self.capability, self.resource)
    }

    fn details(&self) -> serde_json::Value {
        json!({"scope": self.scope, "capability": self.capability, "resource": self.resource})
    }
}

impl Permissions {
    pub async fn grant(
        &self,
        grant: &ComponentGrant<'_>,
        digest: &str,
        by: &By<'_>,
    ) -> Result<(), ComponentError> {
        check_scope(grant.scope)?;
        let mut tx = acloud_base::transactions::begin(&self.db).await?;
        let by = by.administering(&mut tx).await?;
        lock_scope(&mut tx, grant.scope).await?;
        grant_on(&mut tx, grant, digest, by).await?;
        decide(&mut tx, grant.scope, &grant.refusal(), true).await?;
        commit_rights(tx).await?;
        Ok(())
    }

    pub async fn revoke(
        &self,
        grant: &ComponentGrant<'_>,
        by: &By<'_>,
    ) -> Result<(), ComponentError> {
        check_scope(grant.scope)?;
        let resource = grant.stored_resource()?;
        let mut tx = acloud_base::transactions::begin(&self.db).await?;
        let by = by.administering(&mut tx).await?;
        lock_scope(&mut tx, grant.scope).await?;
        decide(&mut tx, grant.scope, &grant.refusal(), false).await?;
        let removed: Vec<String> = sqlx::query_scalar(
            "DELETE FROM plugin_component_grants
             WHERE (scope, plugin_id, resource) = ($1, $2, $4) AND capability = ANY($3)
             RETURNING capability",
        )
        .bind(grant.scope)
        .bind(grant.plugin)
        .bind(taken_back_with(&grant.capability))
        .bind(resource)
        .fetch_all(&mut *tx)
        .await?;
        if !removed.is_empty() {
            let others: Vec<String> = removed
                .into_iter()
                .filter(|capability| capability != grant.capability)
                .collect();
            let mut details = grant.details();
            if !others.is_empty() {
                details["alsoTakenBack"] = others.join(", ").into();
            }
            record(&mut tx, by, "component.revoke_grant", grant.plugin, details).await?;
        }
        commit_rights(tx).await?;
        Ok(())
    }

    pub async fn holds(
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
    by: Administrator,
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
    require_free_port(tx, grant).await?;
    let added = sqlx::query(
        "INSERT INTO plugin_component_grants
         (scope, plugin_id, capability, resource, granted_by, granted_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (scope, plugin_id, capability, resource) DO NOTHING",
    )
    .bind(grant.scope)
    .bind(grant.plugin)
    .bind(grant.capability)
    .bind(resource)
    .bind(by.id())
    .bind(unix_now())
    .execute(&mut *tx)
    .await?
    .rows_affected()
        != 0;
    if added {
        record(tx, by, "component.grant", grant.plugin, grant.details()).await?;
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
        let port = capability_sentence("inbound", Some("7400"), "en");
        assert!(port.title.ends_with("port 7400"));
        let unknown = capability_sentence("clock:set", None, "de");
        assert!(unknown.title.contains("(clock:set)"));
    }
}
