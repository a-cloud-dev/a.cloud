use super::super::Inventory;

const PARTS: &str = include_str!("../../../sql/plugins/component_permanent_parts.sql");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenPort {
    pub name: String,
    pub port: i32,
    pub encryption: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PermanentPart {
    pub plugin: String,
    pub digest: String,
    pub epoch: i64,
    pub ports: Vec<OpenPort>,
}

#[derive(sqlx::FromRow)]
struct Row {
    plugin: String,
    digest: String,
    epoch: i64,
    name: Option<String>,
    port: Option<i32>,
    encryption: Option<String>,
}

impl Row {
    fn split(self) -> (PermanentPart, Option<OpenPort>) {
        let port = self.name.zip(self.port).zip(self.encryption);
        let port = port.map(|((name, port), encryption)| OpenPort {
            name,
            port,
            encryption,
        });
        let part = PermanentPart {
            plugin: self.plugin,
            digest: self.digest,
            epoch: self.epoch,
            ports: Vec::new(),
        };
        (part, port)
    }
}

impl Inventory {
    pub async fn permanent_parts(&self, scope: &str) -> crate::Result<Vec<PermanentPart>> {
        let rows: Vec<Row> = sqlx::query_as(PARTS)
            .bind(scope)
            .fetch_all(&self.db)
            .await?;
        let mut parts: Vec<PermanentPart> = Vec::new();
        for (part, port) in rows.into_iter().map(Row::split) {
            if parts.last().is_none_or(|last| last.plugin != part.plugin) {
                parts.push(part);
            }
            if let Some(last) = parts.last_mut() {
                last.ports.extend(port);
            }
        }
        Ok(parts)
    }
}
