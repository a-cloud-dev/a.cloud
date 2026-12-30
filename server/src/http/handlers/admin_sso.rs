use crate::identity::confirm;
use acloud_api::{EnrolledUser, ProviderView, SsoSettings};
use acloud_core::Cloud;
use acloud_core::identity::{Provider, ProviderForm, SecretChange, TwoFactorPolicy};
use acloud_sso::Oidc;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::handlers::admin_security;
use crate::http::{Failure, Result};
use crate::identity::vault;
use crate::support::Account;
use crate::support::props::lazy_page;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInput {
    #[validate(required.message("required"), max_length(40).message("max_length::max"))]
    slug: String,
    #[validate(required.message("required"), max_length(60).message("max_length::max"))]
    label: String,
    #[validate(required.message("required"), max_length(500).message("max_length::max"))]
    issuer: String,
    #[validate(required.message("required"), max_length(300).message("max_length::max"))]
    client_id: String,
    client_secret: Option<String>,
    #[serde(default)]
    clear_secret: bool,
    #[serde(default)]
    scopes: Option<String>,
    #[serde(default)]
    is_enabled: bool,
    #[serde(default)]
    auto_create: bool,
    #[serde(default)]
    link_by_verified_email: bool,
    #[serde(default)]
    allowed_domains: Vec<String>,
    #[serde(default)]
    allowed_groups: Vec<String>,
    #[serde(default)]
    claim_username: Option<String>,
    #[serde(default)]
    claim_display_name: Option<String>,
    #[serde(default)]
    claim_email: Option<String>,
    claim_quota: Option<String>,
    claim_groups: Option<String>,
    claim_admin: Option<String>,
    claim_title: Option<String>,
    claim_department: Option<String>,
    #[serde(default)]
    admin_values: Vec<String>,
    #[serde(default)]
    sync_groups: bool,
    #[serde(default)]
    provider_handles_second_factor: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct SettingsInput {
    sso_only: bool,
    #[validate(required.message("required"))]
    two_factor_policy: String,
}

pub async fn index(cloud: Inject<Cloud>) -> Result<Page> {
    Ok(inertia::render(
        "admin/Sso",
        lazy_page(
            &["providers", "settings", "enrolled", "security"],
            sso_data(Cloud::clone(&cloud)),
        ),
    ))
}

async fn sso_data(cloud: Cloud) -> Result<Value> {
    let providers: Vec<ProviderView> = cloud
        .identity
        .providers
        .list()
        .await?
        .iter()
        .map(view)
        .collect();
    let settings = SsoSettings {
        sso_only: cloud.identity.policy.is_sso_only().await?,
        two_factor_policy: cloud
            .identity
            .policy
            .two_factor()
            .await?
            .as_str()
            .to_owned(),
        allow_private_networks: laravel::config()
            .section::<crate::config::IdentityConfig>()
            .allow_private_networks,
    };
    let enrolled: Vec<EnrolledUser> = cloud
        .identity
        .factors
        .enrolled()
        .await?
        .into_iter()
        .map(|(id, username)| EnrolledUser { id, username })
        .collect();

    let security = admin_security::overview(&cloud).await?;

    Ok(
        json!({ "providers": providers, "settings": settings, "enrolled": enrolled, "security": security }),
    )
}

pub async fn store(
    session: Session,
    cloud: Inject<Cloud>,
    oidc: Inject<Oidc>,
    Valid(input): Valid<ProviderInput>,
) -> Result<Redirect> {
    confirm::require(&session)?;
    let form = form(&input);
    reachable(&oidc, &form.issuer).await?;
    let sealed = secret(&input)?;
    cloud
        .identity
        .providers
        .create(&form, sealed.as_deref())
        .await
        .map_err(|error| Failure::on_field(error, "slug"))?;

    Ok(Redirect::back())
}

pub async fn update(
    Params(id): Params<i64>,
    session: Session,
    cloud: Inject<Cloud>,
    oidc: Inject<Oidc>,
    Valid(input): Valid<ProviderInput>,
) -> Result<Redirect> {
    confirm::require(&session)?;
    let form = form(&input);
    reachable(&oidc, &form.issuer).await?;
    let change = match (secret(&input)?, input.clear_secret) {
        (Some(sealed), _) => SecretChange::Set(sealed),
        (None, true) => SecretChange::Clear,
        (None, false) => SecretChange::Keep,
    };
    cloud
        .identity
        .providers
        .update(id, &form, change)
        .await
        .map_err(|error| Failure::on_field(error, "slug"))?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Params(id): Params<i64>,
    session: Session,
    cloud: Inject<Cloud>,
) -> Result<Redirect> {
    confirm::require(&session)?;
    cloud.identity.providers.delete(id).await?;

    Ok(Redirect::back())
}

pub async fn update_settings(
    Authenticated(account): Authenticated<Account>,
    session: Session,
    cloud: Inject<Cloud>,
    Valid(input): Valid<SettingsInput>,
) -> Result<Redirect> {
    confirm::require(&session)?;
    let Some(policy) = TwoFactorPolicy::parse(&input.two_factor_policy) else {
        return Err(Failure::invalid("twoFactorPolicy", "invalid"));
    };
    if matches!(policy, TwoFactorPolicy::All | TwoFactorPolicy::Admins)
        && !cloud.identity.factors.has_factor(account.user.id).await?
    {
        return Err(Failure::invalid("twoFactorPolicy", "enroll_first"));
    }
    cloud.identity.policy.set_sso_only(input.sso_only).await?;
    cloud
        .identity
        .policy
        .set_two_factor_by(policy, account.user.id)
        .await?;

    Ok(Redirect::back())
}

async fn reachable(oidc: &Oidc, issuer: &str) -> Result<()> {
    if oidc.check_issuer(issuer).is_err() {
        return Err(Failure::invalid("issuer", "issuer_refused"));
    }
    if oidc.discover_issuer(issuer.trim()).await.is_err() {
        return Err(Failure::invalid("issuer", "issuer_unreachable"));
    }
    Ok(())
}

fn secret(input: &ProviderInput) -> laravel::Result<Option<String>> {
    input
        .client_secret
        .as_deref()
        .filter(|secret| !secret.is_empty())
        .map(vault::seal)
        .transpose()
}

fn form(input: &ProviderInput) -> ProviderForm {
    ProviderForm {
        slug: input.slug.clone(),
        label: input.label.clone(),
        issuer: input.issuer.clone(),
        client_id: input.client_id.clone(),
        scopes: if input
            .scopes
            .as_deref()
            .unwrap_or_default()
            .trim()
            .is_empty()
        {
            "openid profile email".to_owned()
        } else {
            input.scopes.clone().unwrap_or_default()
        },
        is_enabled: input.is_enabled,
        auto_create: input.auto_create,
        link_by_verified_email: input.link_by_verified_email,
        allowed_domains: input.allowed_domains.clone(),
        allowed_groups: input.allowed_groups.clone(),
        claim_username: input.claim_username.clone().unwrap_or_default(),
        claim_display_name: input.claim_display_name.clone().unwrap_or_default(),
        claim_email: input.claim_email.clone().unwrap_or_default(),
        claim_quota: input.claim_quota.clone(),
        claim_groups: input.claim_groups.clone(),
        claim_admin: input.claim_admin.clone(),
        claim_title: input.claim_title.clone(),
        claim_department: input.claim_department.clone(),
        admin_values: input.admin_values.clone(),
        sync_groups: input.sync_groups,
        provider_handles_second_factor: input.provider_handles_second_factor,
    }
}

fn view(provider: &Provider) -> ProviderView {
    ProviderView {
        id: provider.id,
        slug: provider.slug.clone(),
        label: provider.label.clone(),
        issuer: provider.issuer.clone(),
        client_id: provider.client_id.clone(),
        has_secret: provider.client_secret_sealed.is_some(),
        scopes: provider.scopes.clone(),
        is_enabled: provider.is_enabled,
        auto_create: provider.auto_create,
        link_by_verified_email: provider.link_by_verified_email,
        allowed_domains: provider.allowed_domains.clone(),
        allowed_groups: provider.allowed_groups.clone(),
        claim_username: provider.claim_username.clone(),
        claim_display_name: provider.claim_display_name.clone(),
        claim_email: provider.claim_email.clone(),
        claim_quota: provider.claim_quota.clone(),
        claim_groups: provider.claim_groups.clone(),
        claim_admin: provider.claim_admin.clone(),
        claim_title: provider.claim_title.clone(),
        claim_department: provider.claim_department.clone(),
        admin_values: provider.admin_values.clone(),
        sync_groups: provider.sync_groups,
        provider_handles_second_factor: provider.provider_handles_second_factor,
        callback_url: laravel::url::to(&format!("/auth/sso/{}/callback", provider.slug)),
        backchannel_logout_url: laravel::url::to(&format!(
            "/auth/sso/{}/backchannel-logout",
            provider.slug
        )),
    }
}
