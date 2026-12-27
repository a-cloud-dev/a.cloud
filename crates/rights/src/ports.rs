use acloud_base::Result;
use sqlx::PgConnection;

const HOLDER: &str = include_str!("../sql/port_holder.sql");
const ENCRYPTED: &str = "inbound";
const PLAIN: &str = "inbound-plain";
pub const PORT_CAPABILITIES: [&str; 2] = [ENCRYPTED, PLAIN];

pub const fn port_capability(is_always_encrypted: bool) -> &'static str {
    if is_always_encrypted {
        ENCRYPTED
    } else {
        PLAIN
    }
}

pub fn is_port_capability(capability: &str) -> bool {
    PORT_CAPABILITIES.contains(&capability)
}

pub fn taken_back_with<'a>(capability: &'a &'a str) -> &'a [&'a str] {
    if is_port_capability(capability) {
        &PORT_CAPABILITIES
    } else {
        std::slice::from_ref(capability)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct PortHolder {
    pub app: String,
    pub name: String,
}

pub async fn port_holder(
    c: &mut PgConnection,
    port: &str,
    asking: &str,
) -> Result<Option<PortHolder>> {
    Ok(sqlx::query_as(HOLDER)
        .bind(port)
        .bind(asking)
        .fetch_optional(c)
        .await?)
}

pub(crate) async fn reserve_port(
    tx: &mut PgConnection,
    port: &str,
    asking: &str,
) -> Result<Option<PortHolder>> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('acloud_port ' || $1, 0))")
        .bind(port)
        .execute(&mut *tx)
        .await?;
    port_holder(tx, port, asking).await
}
