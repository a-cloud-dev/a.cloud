use sqlx::PgConnection;

use super::{OwnedSecret, Secret, Secrets, checked};
use crate::servers::is_server_name;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};

const OPENED: &str = "SELECT s.sealed, s.person_id FROM plugin_secrets s
    WHERE s.tenant = $1 AND s.plugin_id = $2 AND s.name = $3 AND s.host = $4
      AND (s.person_id IS NULL
        OR EXISTS (SELECT 1 FROM users u WHERE u.id = s.person_id AND NOT u.is_disabled))";
const MAY_KEEP: &str = "SELECT EXISTS (SELECT 1 FROM plugin_component_grants
    WHERE scope = $1 AND plugin_id = $2
      AND capability = 'acloud:platform/secrets' AND resource = '')";

fn place(reach: &str, host: &str, port: u16) -> String {
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    format!("{reach}@{host}:{port}")
}

fn parsed(place: &str) -> Option<(&str, &str, u16)> {
    let (reach, address) = place.split_once('@')?;
    let (host, port) = address.rsplit_once(':')?;
    let name = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    let port = port.parse().ok().filter(|port| *port != 0)?;
    is_server_name(&name).then_some((reach, host, port))
}

pub(super) async fn allowed_place(
    c: &mut PgConnection,
    by: &Invocation,
    wanted: &str,
) -> CapabilityResult<Option<String>> {
    let Some((reach, host, port)) = parsed(wanted) else {
        return Ok(None);
    };
    let mut found = acloud_rights::outgoing(c, &by.scope, &[&by.plugin]).await?;
    let allowed = found.remove(&by.plugin).unwrap_or_default();
    let is_allowed = allowed.is_for(&by.digest) && allowed.may_connect(reach, host, port);
    Ok(is_allowed.then(|| place(reach, host, port)))
}

impl Secrets {
    pub async fn for_connection(
        &self,
        scope: &str,
        (tenant, plugin, name): (&str, &str, &str),
        (reach, host, port): (&str, &str, u16),
    ) -> CapabilityResult<Option<OwnedSecret>> {
        self.require_keeping(scope, plugin).await?;
        let place = place(reach, host, port);
        self.opened((tenant, plugin, checked(name)?), &place).await
    }

    pub(super) async fn require_keeping(&self, scope: &str, plugin: &str) -> CapabilityResult<()> {
        let may_keep = sqlx::query_scalar(MAY_KEEP).bind(scope).bind(plugin);
        if may_keep.fetch_one(&self.db).await? {
            Ok(())
        } else {
            Err(CapabilityError::Denied)
        }
    }

    pub(super) async fn opened(
        &self,
        (tenant, plugin, name): (&str, &str, &str),
        host: &str,
    ) -> CapabilityResult<Option<OwnedSecret>> {
        let found: Option<(String, Option<i64>)> = sqlx::query_as(OPENED)
            .bind(tenant)
            .bind(plugin)
            .bind(name)
            .bind(host)
            .fetch_optional(&self.db)
            .await?;
        let Some((sealed, owner)) = found else {
            return Ok(None);
        };
        let secret = Secret(self.vault.open(&sealed)?);
        Ok(Some(OwnedSecret { secret, owner }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_a_way_a_name_and_a_port() {
        assert_eq!(
            parsed("mailbox@IMAP.Example.org.:993"),
            Some(("mailbox", "IMAP.Example.org.", 993))
        );
        assert_eq!(
            place("mailbox", "IMAP.Example.org.", 993),
            "mailbox@imap.example.org:993"
        );
        for other in [
            "",
            "imap.example.org",
            "imap.example.org:993",
            "mailbox@imap.example.org",
            "mailbox@imap.example.org:0",
            "mailbox@imap.example.org:99999",
            "mailbox@*.example.org:993",
            "mailbox@192.0.2.1:993",
            "mailbox@evil@imap.example.org:993",
        ] {
            assert_eq!(parsed(other), None, "{other}");
        }
    }
}
