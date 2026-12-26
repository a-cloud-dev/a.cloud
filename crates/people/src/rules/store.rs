use sqlx::{FromRow as _, Row as _};

use super::Iam;
use super::model::{Condition, Effect, Kind, Principal, Resource, Rule, RuleFields};
use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

#[derive(sqlx::FromRow)]
struct RuleRow {
    id: i64,
    name: String,
    description: String,
    effect: String,
    actions: Vec<String>,
    principal_kind: Option<String>,
    principal_id: Option<i64>,
    scope_kind: Option<String>,
    scope_id: Option<i64>,
    condition: String,
    condition_role: Option<String>,
    enabled: bool,
    builtin_key: Option<String>,
    created_by: Option<i64>,
    created_at: i64,
    updated_at: i64,
}

const COLUMNS: &str = "id, name, description, effect, actions, principal_kind, principal_id,
    scope_kind, scope_id, condition, condition_role, enabled, builtin_key, created_by,
    created_at, updated_at";

impl RuleRow {
    fn into_rule(self) -> Result<Rule> {
        let principal = match (self.principal_kind, self.principal_id) {
            (Some(kind), Some(id)) => Some(Principal::parse(&kind, id)?),
            _ => None,
        };
        let scope = match (
            self.scope_kind.as_deref().and_then(Kind::parse),
            self.scope_id,
        ) {
            (Some(kind), Some(id)) => Some(Resource { kind, id }),
            _ => None,
        };
        let condition = match self.condition_role {
            Some(role) if self.condition == "role_below" => Condition::RoleBelow(role),
            _ => Condition::Always,
        };
        Ok(Rule {
            id: self.id,
            name: self.name,
            description: self.description,
            effect: Effect::parse(&self.effect)?,
            actions: self.actions,
            principal,
            scope,
            condition,
            enabled: self.enabled,
            builtin: self.builtin_key,
            created_by: self.created_by,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

fn parts(
    fields: &RuleFields,
) -> (
    Option<&'static str>,
    Option<i64>,
    Option<&'static str>,
    Option<i64>,
) {
    (
        fields.principal.map(Principal::kind),
        fields.principal.map(Principal::id),
        fields.scope.map(|scope| scope.kind.as_str()),
        fields.scope.map(|scope| scope.id),
    )
}

fn condition_parts(condition: &Condition) -> (&'static str, Option<&str>) {
    match condition {
        Condition::Always => ("always", None),
        Condition::RoleBelow(role) => ("role_below", Some(role)),
    }
}

const RULES_OF_ONE_STATE: &str = "SELECT s.revision, r.id IS NOT NULL AS is_rule, r.*
    FROM plugin_rights_revision s LEFT JOIN iam_rules r ON true ORDER BY r.id";

pub async fn read_rules<'e>(db: impl sqlx::PgExecutor<'e>) -> Result<(i64, Vec<Rule>)> {
    let rows = sqlx::query(RULES_OF_ONE_STATE).fetch_all(db).await?;
    let revision = rows
        .first()
        .ok_or(Error::NotFound)?
        .try_get::<i64, _>("revision")?;
    let mut rules = Vec::with_capacity(rows.len());
    for row in &rows {
        if row.try_get::<bool, _>("is_rule")? {
            rules.push(RuleRow::from_row(row)?.into_rule()?);
        }
    }
    Ok((revision, rules))
}

impl Iam {
    pub(super) async fn load_rules(&self) -> Result<Vec<Rule>> {
        Ok(read_rules(&mut *self.db.connection().await?).await?.1)
    }

    pub(super) async fn insert_rule(&self, actor: i64, fields: &RuleFields) -> Result<Rule> {
        let (principal_kind, principal_id, scope_kind, scope_id) = parts(fields);
        let (condition, condition_role) = condition_parts(&fields.condition);
        let now = unix_now();
        let mut tx = self.db.begin();
        let row: RuleRow = sqlx::query_as(&format!(
            "INSERT INTO iam_rules (name, description, effect, actions, principal_kind, principal_id,
               scope_kind, scope_id, condition, condition_role, enabled, created_by, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$13) RETURNING {COLUMNS}"
        ))
        .bind(&fields.name)
        .bind(&fields.description)
        .bind(fields.effect.as_str())
        .bind(&fields.actions)
        .bind(principal_kind)
        .bind(principal_id)
        .bind(scope_kind)
        .bind(scope_id)
        .bind(condition)
        .bind(condition_role)
        .bind(fields.enabled)
        .bind(actor)
        .bind(now)
        .fetch_one(tx.conn().await?)
        .await?;
        tx.commit().await?;
        row.into_rule()
    }

    pub(super) async fn replace_rule(&self, id: i64, fields: &RuleFields) -> Result<Rule> {
        let (principal_kind, principal_id, scope_kind, scope_id) = parts(fields);
        let (condition, condition_role) = condition_parts(&fields.condition);
        let mut tx = self.db.begin();
        let row: Option<RuleRow> = sqlx::query_as(&format!(
            "UPDATE iam_rules SET name=$2, description=$3, effect=$4, actions=$5, principal_kind=$6,
               principal_id=$7, scope_kind=$8, scope_id=$9, condition=$10, condition_role=$11,
               enabled=$12, updated_at=$13
             WHERE id = $1 RETURNING {COLUMNS}"
        ))
        .bind(id)
        .bind(&fields.name)
        .bind(&fields.description)
        .bind(fields.effect.as_str())
        .bind(&fields.actions)
        .bind(principal_kind)
        .bind(principal_id)
        .bind(scope_kind)
        .bind(scope_id)
        .bind(condition)
        .bind(condition_role)
        .bind(fields.enabled)
        .bind(unix_now())
        .fetch_optional(tx.conn().await?)
        .await?;
        tx.commit().await?;
        row.ok_or(Error::NotFound)?.into_rule()
    }

    pub(super) async fn set_enabled(&self, id: i64, enabled: bool) -> Result<Rule> {
        let mut tx = self.db.begin();
        let row: Option<RuleRow> = sqlx::query_as(&format!(
            "UPDATE iam_rules SET enabled = $2, updated_at = $3 WHERE id = $1 RETURNING {COLUMNS}"
        ))
        .bind(id)
        .bind(enabled)
        .bind(unix_now())
        .fetch_optional(tx.conn().await?)
        .await?;
        tx.commit().await?;
        row.ok_or(Error::NotFound)?.into_rule()
    }

    pub(super) async fn remove_rule(&self, id: i64) -> Result<()> {
        let mut tx = self.db.begin();
        let deleted = sqlx::query("DELETE FROM iam_rules WHERE id = $1 AND builtin_key IS NULL")
            .bind(id)
            .execute(tx.conn().await?)
            .await?;
        tx.commit().await?;
        if deleted.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub(super) async fn exists(&self, table: &'static str, id: i64) -> Result<bool> {
        let sql = match table {
            "users" => "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1)",
            _ => "SELECT EXISTS (SELECT 1 FROM groups WHERE id = $1)",
        };
        let mut c = self.db.connection().await?;
        Ok(sqlx::query_scalar(sql).bind(id).fetch_one(&mut *c).await?)
    }
}
