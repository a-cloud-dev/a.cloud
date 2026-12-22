use std::sync::Arc;

use acloud_api::{MailRelayTestView, MailRelayView};
use acloud_core::Cloud;
use acloud_core::mail::{RelaySettings, parse_address};
use acloud_mail::Dns;
use acloud_mail::outbound::{DeliveryConfig, Relay, relay::probe};
use acloud_mail::smtp::KeyOpener;
use acloud_mail::submission::{Outgoing, Recipient, Submission};
use laravel::config::Section;
use laravel::prelude::*;

use crate::config::MailConfig;
use crate::http::{Failure, Result};
use crate::identity::vault;
use crate::support::Account;

const MAX_HOST: usize = 253;
const TEST_SUBJECT: &str = "Test message through the mail relay";

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct RelayForm {
    #[validate(required.message("required"), max_length(253).message("max_length::max"))]
    host: String,
    #[validate(min_value(1).message("min_value::min"))]
    port: u16,
    #[validate(max_length(255).message("max_length::max"))]
    username: Option<String>,
    #[validate(max_length(1024).message("max_length::max"))]
    password: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct RelayTest {
    #[validate(max_length(320).message("max_length::max"))]
    to: Option<String>,
}

pub fn view(stored: &RelaySettings) -> MailRelayView {
    MailRelayView {
        host: stored.host.clone(),
        port: stored.port,
        username: stored.username.clone(),
        has_password: stored.password_sealed.is_some(),
    }
}

fn opener() -> KeyOpener {
    Arc::new(|sealed: &str| vault::open(sealed).ok())
}

fn checked_host(host: &str) -> Result<String> {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    let valid = !host.is_empty()
        && host.len() <= MAX_HOST
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if valid {
        Ok(host)
    } else {
        Err(Failure::invalid("host", "invalid"))
    }
}

fn sealed_password(
    form: &RelayForm,
    username: &str,
    kept: Option<String>,
) -> Result<Option<String>> {
    if username.is_empty() {
        return Ok(None);
    }
    let sealed = match form
        .password
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        Some(password) => Some(vault::seal(password)?),
        None => kept,
    };
    sealed
        .map(Some)
        .ok_or_else(|| Failure::invalid("password", "required"))
}

pub async fn update(
    cloud: Inject<Cloud>,
    Valid(form): Valid<RelayForm>,
) -> Result<Json<MailRelayView>> {
    let host = checked_host(&form.host)?;
    let username = form
        .username
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .to_owned();
    let kept = cloud
        .mail
        .relay_settings()
        .await?
        .filter(|stored| stored.username == username)
        .and_then(|stored| stored.password_sealed);
    let stored = RelaySettings {
        host,
        port: form.port,
        password_sealed: sealed_password(&form, &username, kept)?,
        username,
    };
    cloud.mail.set_relay_settings(&stored).await?;

    Ok(Json(view(&stored)))
}

pub async fn destroy(cloud: Inject<Cloud>) -> Result<StatusCode> {
    cloud.mail.clear_relay_settings().await?;

    Ok(StatusCode::NO_CONTENT)
}

async fn send_test(
    cloud: &Cloud,
    submission: &Submission,
    account: &Account,
    to: &str,
) -> std::result::Result<(), String> {
    let address =
        parse_address(to).map_err(|_| "the test address is not an e-mail address".to_owned())?;
    let from = cloud
        .mail
        .addresses_of(account.user.id)
        .await
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|found| found.kind == "primary")
        .ok_or_else(|| "your account has no mail address to send the test from".to_owned())?;
    let outgoing = Outgoing {
        from: Recipient {
            name: account.user.display_name.clone(),
            address: format!("{}@{}", from.local_part, from.domain),
        },
        to: vec![Recipient {
            name: String::new(),
            address: address.canonical(),
        }],
        cc: Vec::new(),
        bcc: Vec::new(),
        subject: TEST_SUBJECT.to_owned(),
        body: "This message was sent through the configured mail relay.".to_owned(),
        message_id: submission.new_message_id(),
        date: submission.now(),
        in_reply_to: None,
        references: Vec::new(),
        attachments: Vec::new(),
        inline_images: Vec::new(),
    };
    submission
        .send(account.user.id, &outgoing)
        .await
        .map(|_| ())
        .map_err(|error| format!("the test message could not be queued: {error:?}"))
}

pub async fn test(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    submission: Inject<Submission>,
    settings: Section<MailConfig>,
    Valid(form): Valid<RelayTest>,
) -> Result<Json<MailRelayTestView>> {
    let stored = cloud
        .mail
        .relay_settings()
        .await?
        .ok_or_else(|| Failure::invalid("relay", "required"))?;
    let relay = Relay::from_settings(&stored, Some(&opener()));
    let dns = Dns::system().map_err(|error| Failure::invalid("relay", error))?;
    let config = DeliveryConfig::new(&settings.hostname, dns);
    if let Err(message) = probe(&config, &relay).await {
        return Ok(Json(MailRelayTestView {
            ok: false,
            message,
            queued: false,
        }));
    }
    let to = form
        .to
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let Some(to) = to else {
        return Ok(Json(MailRelayTestView {
            ok: true,
            message: String::new(),
            queued: false,
        }));
    };
    Ok(Json(
        match send_test(&cloud, &submission, &account, to).await {
            Ok(()) => MailRelayTestView {
                ok: true,
                message: String::new(),
                queued: true,
            },
            Err(message) => MailRelayTestView {
                ok: true,
                message,
                queued: false,
            },
        },
    ))
}
