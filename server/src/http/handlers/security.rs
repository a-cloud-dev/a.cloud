use acloud_api::{IdentityView, NoticeView, PasskeyView, SecurityOverview, SsoButton};
use acloud_core::Cloud;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use serde_json::{Value, json};

use crate::http::Result;
use crate::support::Account;
use crate::support::props::lazy_page;

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
) -> Result<Page> {
    Ok(inertia::render(
        "account/Security",
        lazy_page(
            &["security"],
            security_data(Cloud::clone(&cloud), account.user.id),
        ),
    ))
}

async fn security_data(cloud: Cloud, user_id: i64) -> Result<Value> {
    let totp = cloud.identity.factors.totp(user_id).await?;
    let security = SecurityOverview {
        has_password: cloud.identity.links.has_password(user_id).await?,
        two_factor_policy: cloud
            .identity
            .policy
            .two_factor()
            .await?
            .as_str()
            .to_owned(),
        must_enroll: cloud.identity.policy.must_enroll(user_id).await?,
        totp_enabled: totp.is_some_and(|state| state.is_confirmed),
        recovery_remaining: cloud.identity.factors.recovery_remaining(user_id).await?,
        passkeys: passkeys(&cloud, user_id).await?,
        notices: notices(&cloud, user_id).await?,
        identities: identities(&cloud, user_id).await?,
        linkable: linkable(&cloud).await?,
    };

    Ok(json!({ "security": security }))
}

async fn identities(cloud: &Cloud, user_id: i64) -> Result<Vec<IdentityView>> {
    Ok(cloud
        .identity
        .links
        .list(user_id)
        .await?
        .into_iter()
        .map(|identity| IdentityView {
            id: identity.id,
            provider: identity.provider_label.unwrap_or(identity.issuer),
            email: identity.email,
            created_at: identity.created_at,
            last_login_at: identity.last_login_at,
        })
        .collect())
}

async fn linkable(cloud: &Cloud) -> Result<Vec<SsoButton>> {
    Ok(cloud
        .identity
        .providers
        .list_enabled()
        .await?
        .into_iter()
        .map(|provider| SsoButton {
            slug: provider.slug,
            label: provider.label,
        })
        .collect())
}

async fn passkeys(cloud: &Cloud, user_id: i64) -> Result<Vec<PasskeyView>> {
    Ok(cloud
        .identity
        .passkeys
        .list(user_id)
        .await?
        .into_iter()
        .map(|row| PasskeyView {
            id: row.id,
            name: row.name,
            created_at: row.created_at,
            last_used_at: row.last_used_at,
        })
        .collect())
}

async fn notices(cloud: &Cloud, user_id: i64) -> Result<Vec<NoticeView>> {
    Ok(cloud
        .identity
        .notices
        .list(user_id, 20)
        .await?
        .into_iter()
        .map(|notice| NoticeView {
            id: notice.id,
            details: serde_json::from_str(&notice.message).unwrap_or_default(),
            message: fallback_text(&notice.kind),
            kind: notice.kind,
            created_at: notice.created_at,
            is_read: notice.read_at.is_some(),
        })
        .collect())
}

fn fallback_text(kind: &str) -> String {
    match kind {
        "new_device" => "Signed in from a new device".to_owned(),
        "codes_guessed" => "Many wrong codes were tried for this account".to_owned(),
        other => other.replace('_', " "),
    }
}
