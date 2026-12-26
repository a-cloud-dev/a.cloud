use acloud_base::Tx;
use acloud_people::By;
use acloud_rights::{Grant, decide, give, take_back};
use sqlx::PgConnection;

use super::capabilities::CAPABILITIES;
use super::check_scope;
use super::error::ComponentError;
use super::generations::lock_scope;
use super::outgoing::SOMEWHERE;
use super::ports::require_free_port;
use acloud_rights::Refusal as ComponentRefusal;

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

    fn stored(&self) -> crate::Result<Grant<'_>> {
        Ok(Grant {
            scope: self.scope,
            app: self.plugin,
            capability: self.capability,
            resource: self.stored_resource()?,
        })
    }
}

pub async fn holds(
    c: &mut PgConnection,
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
        .fetch_one(c)
        .await?)
}

pub async fn grant(
    tx: &mut Tx,
    grant: &ComponentGrant<'_>,
    digest: &str,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    check_scope(grant.scope)?;
    let c = tx.conn().await?;
    by.administering(c).await?;
    lock_scope(c, grant.scope).await?;
    grant_on(c, grant, digest, by).await?;
    let refusal = ComponentRefusal::permission(grant.plugin, grant.capability, grant.resource);
    decide(c, grant.scope, &refusal, true, by).await?;
    Ok(())
}

pub async fn revoke(
    tx: &mut Tx,
    grant: &ComponentGrant<'_>,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    check_scope(grant.scope)?;
    let stored = grant.stored()?;
    let c = tx.conn().await?;
    by.administering(c).await?;
    lock_scope(c, grant.scope).await?;
    take_back(c, &stored, by).await?;
    Ok(())
}

pub(super) async fn grant_on(
    tx: &mut PgConnection,
    grant: &ComponentGrant<'_>,
    digest: &str,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    if !is_known_capability(grant.capability) {
        return Err(ComponentError::UnsupportedCapability {
            capability: grant.capability.to_owned(),
        });
    }
    let stored = grant.stored()?;
    let is_declared: bool = sqlx::query_scalar(DECLARES)
        .bind(grant.plugin)
        .bind(digest)
        .bind(grant.capability)
        .bind(stored.resource)
        .fetch_one(&mut *tx)
        .await?;
    if !is_declared {
        return Err(ComponentError::NotDeclared);
    }
    require_free_port(tx, grant).await?;
    give(tx, &stored, by).await?;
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
