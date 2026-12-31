use serde_json::{Value, json};
use sqlx::PgConnection;

use super::{ApprovedServer, Servers};
use acloud_apps::door::enter;
use acloud_base::rights::commit_rights;
use acloud_people::{Administrator, By};
use acloud_rights::audit::record_by;
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};

const DECLARED: &str = "WITH live AS (SELECT m.digest FROM plugin_component_scopes s
        JOIN plugin_component_live_members m
          ON m.scope = s.scope AND m.generation = s.active_generation
        WHERE m.plugin_id = $1)
    SELECT a.manifest_json -> 'servers' -> $2 FROM plugin_component_artifacts a
    WHERE a.plugin_id = $1 AND coalesce(a.manifest_json -> 'servers' ? $2, false)
      AND (NOT EXISTS (SELECT 1 FROM live) OR a.digest IN (SELECT digest FROM live))
    LIMIT 1";
const KEPT: &str = "SELECT need, host, port, in_network, ca FROM plugin_servers
    WHERE tenant = $1 AND plugin_id = $2 ORDER BY need, created_at, host, port";
const IS_ENTERED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_servers
    WHERE tenant = $1 AND plugin_id = $2 AND host = $3 AND port = $4)";
const SET_NETWORK: &str = "UPDATE plugin_servers SET in_network = $5
    WHERE tenant = $1 AND plugin_id = $2 AND host = $3 AND port = $4
    RETURNING need, host, port, in_network, ca";
const ONLY_ONE: &str = "DELETE FROM plugin_servers
    WHERE tenant = $1 AND plugin_id = $2 AND need = $3 RETURNING host, port";
const KEEP: &str = "INSERT INTO plugin_servers
    (tenant, plugin_id, need, host, port, in_network, ca, created_at)
    VALUES ($1, $2, $3, $4, $5, $6, $7, (extract(epoch FROM clock_timestamp()) * 1000000)::bigint)";
const FORGET: &str = "DELETE FROM plugin_servers
    WHERE tenant = $1 AND plugin_id = $2 AND host = $3 AND port = $4";
const FORGET_UNBOUND_SECRETS: &str = "DELETE FROM plugin_secrets s
    WHERE s.tenant = $1 AND s.plugin_id = $2 AND s.host <> ''
      AND position('@' IN s.host) = 0
      AND NOT EXISTS (SELECT 1 FROM plugin_servers v
          WHERE (v.tenant, v.plugin_id) = (s.tenant, s.plugin_id)
            AND s.host = CASE v.port WHEN 443 THEN v.host ELSE v.host || ':' || v.port END)
      AND NOT EXISTS (SELECT 1 FROM plugin_component_artifacts a
          WHERE a.plugin_id = s.plugin_id
            AND coalesce(a.manifest_json -> 'capabilities' -> 'http' ? s.host, false))";

const MAX_ENTRIES: usize = 64;
const MAX_CA: usize = 64 * 1024;

fn is_label(label: &str) -> bool {
    (1..=63).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub(crate) fn is_server_name(host: &str) -> bool {
    let ends_in_a_name = host
        .rsplit('.')
        .next()
        .is_some_and(|last| last.bytes().any(|byte| byte.is_ascii_lowercase()));
    host.len() <= 253 && ends_in_a_name && host.split('.').all(is_label)
}

fn checked(server: &ApprovedServer) -> CapabilityResult<()> {
    if !is_server_name(&server.host) {
        return Err(CapabilityError::Invalid(
            "give the server by its name, such as tracker.example.org".into(),
        ));
    }
    if !(1..=65535).contains(&server.port) {
        return Err(CapabilityError::Invalid(
            "a port is a number from 1 to 65535".into(),
        ));
    }
    let is_certificate = |ca: &String| {
        ca.len() <= MAX_CA && ca.trim_start().starts_with("-----BEGIN CERTIFICATE-----")
    };
    if server.ca.as_ref().is_some_and(|ca| !is_certificate(ca)) {
        return Err(CapabilityError::Invalid(
            "the certificate authority is a PEM certificate".into(),
        ));
    }
    Ok(())
}

async fn make_room(
    tx: &mut PgConnection,
    (tenant, plugin): (&str, &str),
    need: &str,
) -> CapabilityResult<Option<String>> {
    let declared: Option<Value> = sqlx::query_scalar(DECLARED)
        .bind(plugin)
        .bind(need)
        .fetch_optional(&mut *tx)
        .await?;
    let declared = declared
        .ok_or_else(|| CapabilityError::Invalid("the app does not ask for such a server".into()))?;
    if declared.get("many").and_then(Value::as_bool) == Some(true) {
        return Ok(None);
    }
    let left: Vec<(String, i32)> = sqlx::query_as(ONLY_ONE)
        .bind(tenant)
        .bind(plugin)
        .bind(need)
        .fetch_all(tx)
        .await?;
    let names = left.iter().map(|(host, port)| format!("{host}:{port}"));
    let names = names.collect::<Vec<_>>().join(", ");
    Ok(Some(names).filter(|names| !names.is_empty()))
}

async fn refuse_entered(
    tx: &mut PgConnection,
    (tenant, plugin): (&str, &str),
    server: &ApprovedServer,
) -> CapabilityResult<()> {
    let is_entered: bool = sqlx::query_scalar(IS_ENTERED)
        .bind(tenant)
        .bind(plugin)
        .bind(&server.host)
        .bind(server.port)
        .fetch_one(tx)
        .await?;
    if is_entered {
        return Err(CapabilityError::Invalid(format!(
            "{}:{} is already entered",
            server.host, server.port
        )));
    }
    Ok(())
}

async fn note_approval(
    tx: &mut PgConnection,
    (tenant, plugin): (&str, &str),
    (server, replaced): (&ApprovedServer, Option<String>),
    by: Administrator<'_>,
) -> CapabilityResult<()> {
    let authority = server
        .ca
        .as_ref()
        .map(|ca| blake3::hash(ca.as_bytes()).to_hex().to_string());
    let details = json!({ "scope": tenant, "host": server.host, "port": server.port,
        "need": server.need, "inNetwork": server.in_network, "authority": authority, "replaced": replaced });
    record_by(tx, by, "component.server.approve", plugin, details).await?;
    Ok(())
}

pub async fn approved(
    c: &mut PgConnection,
    (tenant, plugin): (&str, &str),
) -> acloud_base::Result<Vec<ApprovedServer>> {
    Ok(sqlx::query_as(KEPT)
        .bind(tenant)
        .bind(plugin)
        .fetch_all(c)
        .await?)
}

impl Servers {
    pub async fn approve(
        &self,
        at: (&str, &str),
        server: &ApprovedServer,
        by: &By<'_>,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        approve_on(&mut tx, at, server, by).await?;
        commit_rights(tx).await?;
        Ok(())
    }

    pub async fn allow_in_network(
        &self,
        at: (&str, &str),
        (host, port): (&str, i32),
        by: &By<'_>,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        set_network(&mut tx, at, (host, port, true), by).await?;
        commit_rights(tx).await?;
        Ok(())
    }

    pub async fn remove(
        &self,
        at: (&str, &str),
        server: (&str, i32),
        by: &By<'_>,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        take_out(&mut tx, at, server, by).await?;
        forget_unbound_secrets(&mut tx, at).await?;
        commit_rights(tx).await?;
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerChange {
    pub gone: Vec<(String, i32)>,
    pub narrowed: Vec<(String, i32)>,
    pub added: Vec<ApprovedServer>,
    pub opened: Vec<(String, i32)>,
}

pub async fn change_on(
    tx: &mut PgConnection,
    at: (&str, &str),
    change: &ServerChange,
    by: &By<'_>,
) -> CapabilityResult<()> {
    for (host, port) in &change.gone {
        take_out(tx, at, (host, *port), by).await?;
    }
    for (host, port) in &change.narrowed {
        set_network(tx, at, (host, *port, false), by).await?;
    }
    for server in &change.added {
        enter_server(tx, at, server, by).await?;
    }
    for (host, port) in &change.opened {
        set_network(tx, at, (host, *port, true), by).await?;
    }
    forget_unbound_secrets(tx, at).await
}

async fn forget_unbound_secrets(
    tx: &mut PgConnection,
    (tenant, plugin): (&str, &str),
) -> CapabilityResult<()> {
    sqlx::query(FORGET_UNBOUND_SECRETS)
        .bind(tenant)
        .bind(plugin)
        .execute(tx)
        .await?;
    Ok(())
}

async fn approve_on(
    tx: &mut PgConnection,
    at: (&str, &str),
    server: &ApprovedServer,
    by: &By<'_>,
) -> CapabilityResult<()> {
    enter_server(tx, at, server, by).await?;
    forget_unbound_secrets(tx, at).await
}

async fn enter_server(
    tx: &mut PgConnection,
    (tenant, plugin): (&str, &str),
    server: &ApprovedServer,
    by: &By<'_>,
) -> CapabilityResult<()> {
    checked(server)?;
    let entered = enter(tx, plugin, by).await?;
    entered.require_approval(|| format!("{}:{}", server.host, server.port))?;
    let by = entered.by();
    acloud_store::lock_app(tx, plugin).await?;
    refuse_entered(tx, (tenant, plugin), server).await?;
    let replaced = make_room(tx, (tenant, plugin), &server.need).await?;
    let own = format!("{}:{}", server.host, server.port);
    let replaced = replaced.filter(|names| *names != own);
    sqlx::query(KEEP)
        .bind(tenant)
        .bind(plugin)
        .bind(&server.need)
        .bind(&server.host)
        .bind(server.port)
        .bind(server.in_network)
        .bind(&server.ca)
        .execute(&mut *tx)
        .await?;
    let kept: Vec<ApprovedServer> = sqlx::query_as(KEPT)
        .bind(tenant)
        .bind(plugin)
        .fetch_all(&mut *tx)
        .await?;
    if kept.len() > MAX_ENTRIES {
        return Err(CapabilityError::Limit("64 servers at most".into()));
    }
    note_approval(tx, (tenant, plugin), (server, replaced), by).await?;
    Ok(())
}

async fn set_network(
    tx: &mut PgConnection,
    (tenant, plugin): (&str, &str),
    (host, port, is_inside): (&str, i32, bool),
    by: &By<'_>,
) -> CapabilityResult<()> {
    let entered = enter(tx, plugin, by).await?;
    if is_inside {
        entered.require_approval(|| format!("{host}:{port}"))?;
    }
    let by = entered.by();
    acloud_store::lock_app(tx, plugin).await?;
    let changed: Option<ApprovedServer> = sqlx::query_as(SET_NETWORK)
        .bind(tenant)
        .bind(plugin)
        .bind(host)
        .bind(port)
        .bind(is_inside)
        .fetch_optional(&mut *tx)
        .await?;
    let server =
        changed.ok_or_else(|| CapabilityError::Invalid("there is no such server".into()))?;
    note_approval(tx, (tenant, plugin), (&server, None), by).await?;
    Ok(())
}

async fn take_out(
    tx: &mut PgConnection,
    (tenant, plugin): (&str, &str),
    (host, port): (&str, i32),
    by: &By<'_>,
) -> CapabilityResult<()> {
    let by = enter(tx, plugin, by).await?.by();
    acloud_store::lock_app(tx, plugin).await?;
    sqlx::query(FORGET)
        .bind(tenant)
        .bind(plugin)
        .bind(host)
        .bind(port)
        .execute(&mut *tx)
        .await?;
    let details = json!({ "scope": tenant, "host": host, "port": port });
    record_by(tx, by, "component.server.remove", plugin, details).await?;
    Ok(())
}
