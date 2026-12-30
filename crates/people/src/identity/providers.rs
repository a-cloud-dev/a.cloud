use std::fmt;

use sqlx::PgPool;

use crate::position::{Changeable, let_go};
use acloud_base::secret::unix_now;
use acloud_base::{Error, Result};

const MAX_SLUG: usize = 40;
const MAX_LABEL: usize = 60;
const REQUIRED_SCOPE: &str = "openid";

#[derive(Clone, sqlx::FromRow)]
pub struct Provider {
    pub id: i64,
    pub slug: String,
    pub label: String,
    pub issuer: String,
    pub client_id: String,
    pub client_secret_sealed: Option<String>,
    pub scopes: String,
    pub is_enabled: bool,
    pub auto_create: bool,
    pub link_by_verified_email: bool,
    pub allowed_domains: Vec<String>,
    pub allowed_groups: Vec<String>,
    pub claim_username: String,
    pub claim_display_name: String,
    pub claim_email: String,
    pub claim_quota: Option<String>,
    pub claim_groups: Option<String>,
    pub claim_admin: Option<String>,
    pub claim_title: Option<String>,
    pub claim_department: Option<String>,
    pub admin_values: Vec<String>,
    pub sync_groups: bool,
    pub provider_handles_second_factor: bool,
    pub created_at: i64,
}

impl fmt::Debug for Provider {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Provider")
            .field("id", &self.id)
            .field("slug", &self.slug)
            .field("issuer", &self.issuer)
            .field("client_id", &self.client_id)
            .field("client_secret", &"[redacted]")
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug)]
pub struct ProviderForm {
    pub slug: String,
    pub label: String,
    pub issuer: String,
    pub client_id: String,
    pub scopes: String,
    pub is_enabled: bool,
    pub auto_create: bool,
    pub link_by_verified_email: bool,
    pub allowed_domains: Vec<String>,
    pub allowed_groups: Vec<String>,
    pub claim_username: String,
    pub claim_display_name: String,
    pub claim_email: String,
    pub claim_quota: Option<String>,
    pub claim_groups: Option<String>,
    pub claim_admin: Option<String>,
    pub claim_title: Option<String>,
    pub claim_department: Option<String>,
    pub admin_values: Vec<String>,
    pub sync_groups: bool,
    pub provider_handles_second_factor: bool,
}

#[derive(Clone, Debug)]
pub enum SecretChange {
    Keep,
    Clear,
    Set(String),
}

#[derive(Clone)]
pub struct Providers {
    db: PgPool,
}

impl Providers {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn list(&self) -> Result<Vec<Provider>> {
        Ok(
            sqlx::query_as("SELECT * FROM oidc_providers ORDER BY lower(label), id")
                .fetch_all(&self.db)
                .await?,
        )
    }

    pub async fn list_enabled(&self) -> Result<Vec<Provider>> {
        Ok(sqlx::query_as(
            "SELECT * FROM oidc_providers WHERE is_enabled ORDER BY lower(label), id",
        )
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn find(&self, id: i64) -> Result<Provider> {
        Ok(sqlx::query_as("SELECT * FROM oidc_providers WHERE id = $1")
            .bind(id)
            .fetch_one(&self.db)
            .await?)
    }

    pub async fn find_by_slug(&self, slug: &str) -> Result<Provider> {
        Ok(
            sqlx::query_as("SELECT * FROM oidc_providers WHERE slug = $1")
                .bind(slug)
                .fetch_one(&self.db)
                .await?,
        )
    }

    pub async fn create(
        &self,
        form: &ProviderForm,
        sealed_secret: Option<&str>,
    ) -> Result<Provider> {
        let form = validated(form)?;
        sqlx::query_as(
            "INSERT INTO oidc_providers (slug, label, issuer, client_id, client_secret_sealed, scopes,
               is_enabled, auto_create, link_by_verified_email, allowed_domains, allowed_groups,
               claim_username, claim_display_name, claim_email, claim_quota, claim_groups, claim_admin,
               admin_values, sync_groups, provider_handles_second_factor, created_at, claim_title, claim_department)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23)
             RETURNING *",
        )
        .bind(&form.slug)
        .bind(&form.label)
        .bind(&form.issuer)
        .bind(&form.client_id)
        .bind(sealed_secret)
        .bind(&form.scopes)
        .bind(form.is_enabled)
        .bind(form.auto_create)
        .bind(form.link_by_verified_email)
        .bind(&form.allowed_domains)
        .bind(&form.allowed_groups)
        .bind(&form.claim_username)
        .bind(&form.claim_display_name)
        .bind(&form.claim_email)
        .bind(&form.claim_quota)
        .bind(&form.claim_groups)
        .bind(&form.claim_admin)
        .bind(&form.admin_values)
        .bind(form.sync_groups)
        .bind(form.provider_handles_second_factor)
        .bind(unix_now())
        .bind(&form.claim_title)
        .bind(&form.claim_department)
        .fetch_one(&self.db)
        .await
        .map_err(|error| Error::from(error).or_exists(&form.slug))
    }

    pub async fn update(
        &self,
        id: i64,
        form: &ProviderForm,
        secret: SecretChange,
    ) -> Result<Provider> {
        let form = validated(form)?;
        let (replace, sealed) = match secret {
            SecretChange::Keep => (false, None),
            SecretChange::Clear => (true, None),
            SecretChange::Set(sealed) => (true, Some(sealed)),
        };
        let mut tx = self.db.begin().await?;
        let updated = sqlx::query_as(
            "UPDATE oidc_providers SET slug=$2, label=$3, issuer=$4, client_id=$5, scopes=$6,
               is_enabled=$7, auto_create=$8, link_by_verified_email=$9, allowed_domains=$10,
               allowed_groups=$11, claim_username=$12, claim_display_name=$13, claim_email=$14,
               claim_quota=$15, claim_groups=$16, claim_admin=$17, admin_values=$18, sync_groups=$19,
               provider_handles_second_factor=$20,
               client_secret_sealed = CASE WHEN $21 THEN $22 ELSE client_secret_sealed END,
               claim_title=$23, claim_department=$24
             WHERE id = $1 RETURNING *",
        )
        .bind(id)
        .bind(&form.slug)
        .bind(&form.label)
        .bind(&form.issuer)
        .bind(&form.client_id)
        .bind(&form.scopes)
        .bind(form.is_enabled)
        .bind(form.auto_create)
        .bind(form.link_by_verified_email)
        .bind(&form.allowed_domains)
        .bind(&form.allowed_groups)
        .bind(&form.claim_username)
        .bind(&form.claim_display_name)
        .bind(&form.claim_email)
        .bind(&form.claim_quota)
        .bind(&form.claim_groups)
        .bind(&form.claim_admin)
        .bind(&form.admin_values)
        .bind(form.sync_groups)
        .bind(form.provider_handles_second_factor)
        .bind(replace)
        .bind(sealed)
        .bind(&form.claim_title)
        .bind(&form.claim_department)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| Error::from(error).or_exists(&form.slug))?;
        let no_longer = Changeable {
            title: !form.is_enabled || form.claim_title.is_none(),
            department: !form.is_enabled || form.claim_department.is_none(),
        };
        let_go(&mut tx, id, no_longer, None).await?;
        tx.commit().await?;
        Ok(updated)
    }

    pub async fn delete(&self, id: i64) -> Result<()> {
        let deleted = sqlx::query("DELETE FROM oidc_providers WHERE id = $1")
            .bind(id)
            .execute(&self.db)
            .await?;
        if deleted.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }
}

fn validated(form: &ProviderForm) -> Result<ProviderForm> {
    let slug = form.slug.trim().to_lowercase();
    let valid_slug = !slug.is_empty()
        && slug.len() <= MAX_SLUG
        && slug.starts_with(|first: char| first.is_ascii_lowercase() || first.is_ascii_digit())
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    if !valid_slug {
        return Err(Error::invalid(
            "slug",
            "use lowercase letters, digits and dashes",
        ));
    }
    let label = form.label.trim().to_owned();
    if label.is_empty() || label.chars().count() > MAX_LABEL {
        return Err(Error::invalid("label", "use 1 to 60 characters"));
    }
    let issuer = form.issuer.trim().to_owned();
    if !(issuer.starts_with("https://") || issuer.starts_with("http://")) || issuer.len() > 500 {
        return Err(Error::invalid(
            "issuer",
            "use the issuer URL, starting with https://",
        ));
    }
    let client_id = form.client_id.trim().to_owned();
    if client_id.is_empty() || client_id.len() > 300 {
        return Err(Error::invalid("clientId", "enter the client id"));
    }
    let scopes = scope_list(&form.scopes);
    if !scopes.split(' ').any(|scope| scope == REQUIRED_SCOPE) {
        return Err(Error::invalid("scopes", "the openid scope is required"));
    }
    Ok(ProviderForm {
        slug,
        label,
        issuer,
        client_id,
        scopes,
        allowed_domains: normalized(&form.allowed_domains, true),
        allowed_groups: normalized(&form.allowed_groups, false),
        admin_values: normalized(&form.admin_values, false),
        claim_username: claim_name(&form.claim_username, "preferred_username"),
        claim_display_name: claim_name(&form.claim_display_name, "name"),
        claim_email: claim_name(&form.claim_email, "email"),
        claim_quota: optional(form.claim_quota.as_deref()),
        claim_groups: optional(form.claim_groups.as_deref()),
        claim_admin: optional(form.claim_admin.as_deref()),
        claim_title: optional(form.claim_title.as_deref()),
        claim_department: optional(form.claim_department.as_deref()),
        ..form.clone()
    })
}

fn scope_list(scopes: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for scope in scopes.split_whitespace() {
        if !seen.contains(&scope) {
            seen.push(scope);
        }
    }
    seen.join(" ")
}

fn normalized(values: &[String], lowercase: bool) -> Vec<String> {
    let mut cleaned: Vec<String> = Vec::new();
    for value in values {
        let value = value.trim();
        let value = if lowercase {
            value.trim_start_matches('@').to_lowercase()
        } else {
            value.to_owned()
        };
        if !value.is_empty() && !cleaned.contains(&value) {
            cleaned.push(value);
        }
    }
    cleaned
}

fn claim_name(value: &str, fallback: &str) -> String {
    match value.trim() {
        "" => fallback.to_owned(),
        name => name.to_owned(),
    }
}

fn optional(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}
