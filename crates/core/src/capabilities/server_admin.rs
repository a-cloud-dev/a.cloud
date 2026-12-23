use serde_json::{Value, json};
use sqlx::PgConnection;

use super::audit::record;
use super::settings::require_operator;
use super::{ApprovedServer, Capabilities, CapabilityError, CapabilityResult};
use crate::plugins::Plugins;

const DECLARED: &str = "SELECT manifest_json -> 'servers' -> $2 FROM plugin_component_artifacts
    WHERE plugin_id = $1 AND coalesce(manifest_json -> 'servers' ? $2, false) LIMIT 1";
const KEPT: &str = "SELECT need, host, port, in_network, ca FROM plugin_servers
    WHERE tenant = $1 AND plugin_id = $2 ORDER BY need, created_at, host, port";
const ENTERED: &str = "SELECT need, host, port, in_network, ca FROM plugin_servers
    WHERE tenant = $1 AND plugin_id = $2 AND host = $3 AND port = $4";
const ONLY_ONE: &str = "DELETE FROM plugin_servers
    WHERE tenant = $1 AND plugin_id = $2 AND need = $3";
const KEEP: &str = "INSERT INTO plugin_servers
    (tenant, plugin_id, need, host, port, in_network, ca, created_at)
    VALUES ($1, $2, $3, $4, $5, $6, $7, (extract(epoch FROM clock_timestamp()) * 1000000)::bigint)
    ON CONFLICT (tenant, plugin_id, host, port) DO UPDATE SET need = excluded.need,
        in_network = excluded.in_network, ca = excluded.ca";
const FORGET: &str = "DELETE FROM plugin_servers
    WHERE tenant = $1 AND plugin_id = $2 AND host = $3 AND port = $4";
const FORGET_UNBOUND_SECRETS: &str = "DELETE FROM plugin_secrets s
    WHERE s.tenant = $1 AND s.plugin_id = $2 AND s.host <> ''
      AND NOT EXISTS (SELECT 1 FROM plugin_servers v
          WHERE (v.tenant, v.plugin_id, v.host) = (s.tenant, s.plugin_id, s.host))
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

fn is_server_name(host: &str) -> bool {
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
) -> CapabilityResult<()> {
    let declared: Option<Value> = sqlx::query_scalar(DECLARED)
        .bind(plugin)
        .bind(need)
        .fetch_optional(&mut *tx)
        .await?;
    let declared = declared
        .ok_or_else(|| CapabilityError::Invalid("the app does not ask for such a server".into()))?;
    if declared.get("many").and_then(Value::as_bool) != Some(true) {
        sqlx::query(ONLY_ONE)
            .bind(tenant)
            .bind(plugin)
            .bind(need)
            .execute(tx)
            .await?;
    }
    Ok(())
}

impl Plugins {
    pub async fn component_servers(
        &self,
        tenant: &str,
        plugin: &str,
    ) -> crate::Result<Vec<ApprovedServer>> {
        Ok(sqlx::query_as(KEPT)
            .bind(tenant)
            .bind(plugin)
            .fetch_all(&self.db)
            .await?)
    }
}

impl Capabilities {
    pub async fn approve_server(
        &self,
        (tenant, plugin): (&str, &str),
        server: &ApprovedServer,
        operator: i64,
    ) -> CapabilityResult<()> {
        checked(server)?;
        let mut tx = self.db.begin().await?;
        require_operator(&mut tx, operator).await?;
        make_room(&mut tx, (tenant, plugin), &server.need).await?;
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
        sqlx::query(FORGET_UNBOUND_SECRETS)
            .bind(tenant)
            .bind(plugin)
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
        let details = json!({ "scope": tenant, "host": server.host, "port": server.port,
            "need": server.need, "inNetwork": server.in_network });
        record(
            &mut tx,
            Some(operator),
            "component.server.approve",
            plugin,
            details,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn allow_in_network(
        &self,
        (tenant, plugin): (&str, &str),
        (host, port): (&str, i32),
        operator: i64,
    ) -> CapabilityResult<()> {
        let entered: Option<ApprovedServer> = sqlx::query_as(ENTERED)
            .bind(tenant)
            .bind(plugin)
            .bind(host)
            .bind(port)
            .fetch_optional(&self.db)
            .await?;
        let server =
            entered.ok_or_else(|| CapabilityError::Invalid("there is no such server".into()))?;
        let allowed = ApprovedServer {
            in_network: true,
            ..server
        };
        self.approve_server((tenant, plugin), &allowed, operator)
            .await
    }

    pub async fn remove_server(
        &self,
        (tenant, plugin): (&str, &str),
        (host, port): (&str, i32),
        operator: i64,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        require_operator(&mut tx, operator).await?;
        sqlx::query(FORGET)
            .bind(tenant)
            .bind(plugin)
            .bind(host)
            .bind(port)
            .execute(&mut *tx)
            .await?;
        sqlx::query(FORGET_UNBOUND_SECRETS)
            .bind(tenant)
            .bind(plugin)
            .execute(&mut *tx)
            .await?;
        let details = json!({ "scope": tenant, "host": host, "port": port });
        record(
            &mut tx,
            Some(operator),
            "component.server.remove",
            plugin,
            details,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
