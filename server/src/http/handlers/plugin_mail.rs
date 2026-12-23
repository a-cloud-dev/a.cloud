use std::sync::OnceLock;

use acloud_api::PluginMail;
use acloud_core::Cloud;
use acloud_core::capabilities::{CapabilityError, Invocation, MailView};
use acloud_platform::{Outbound, Pictures, sniffed};
use axum::Extension;
use axum::body::Body;
use axum::http::header;
use axum::response::Response;
use laravel::prelude::*;

use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::handlers::plugin_files::{missing, opened};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::support::Account;
use crate::support::fetch_turns::turn_of;

const READS_MAIL: &str = "acloud:platform/mail@1.0.0";

#[laravel::input]
pub struct Consent {
    #[serde(rename = "forSender")]
    for_sender: bool,
}

fn refused(error: CapabilityError) -> Failure {
    match error {
        CapabilityError::Denied => Failure::from(laravel::abort(403)),
        CapabilityError::NotFound => missing(),
        CapabilityError::Invalid(reason) | CapabilityError::Conflict(reason) => {
            Failure::invalid("message", &reason)
        }
        CapabilityError::Limit(reason) => Failure::from(laravel::abort_with(413, reason)),
        CapabilityError::Unavailable => Failure::from(laravel::abort(503)),
    }
}

async fn reader(
    account: &Account,
    zone: &ResolvedZone,
    plugin: &str,
) -> Result<(Inject<Cloud>, Invocation)> {
    let caller = caller(account, zone);
    let (cloud, flight) = opened(plugin, &caller).await?;
    let invocation = flight
        .person_using(plugin, &caller, READS_MAIL)
        .await
        .map_err(|_| Failure::from(laravel::abort(403)))?;
    Ok((cloud, invocation))
}

fn mail(cloud: &Cloud) -> acloud_core::capabilities::Capabilities {
    acloud_core::capabilities::Capabilities::new(cloud.db.clone())
        .with_blobs(cloud.blobs.clone())
        .with_mail(cloud.mail.clone())
}

fn base(plugin: &str, message: &str) -> String {
    format!("/plugin-mail/{plugin}/{message}")
}

fn shown(view: MailView) -> Result<Json<PluginMail>> {
    let blocks = serde_json::from_str(&view.display.blocks)
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    Ok(Json(PluginMail {
        blocks,
        remote_pictures: u32::try_from(view.display.remote.len()).unwrap_or(u32::MAX),
        shows_pictures: view.shows_pictures,
        sender: view.sender,
        is_cut: view.display.is_cut,
    }))
}

pub(crate) async fn show(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, message)): Params<(String, String)>,
) -> Result<Json<PluginMail>> {
    let (cloud, invocation) = reader(&account, &zone, &plugin).await?;
    let view = mail(&cloud)
        .mail_view(&invocation, &message, &base(&plugin, &message))
        .await
        .map_err(refused)?;
    shown(view)
}

pub(crate) async fn allow(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, message)): Params<(String, String)>,
    request: Request,
) -> Result<Json<PluginMail>> {
    refuse_other_sites(request.headers())?;
    let input: Consent = request.parse()?;
    let (cloud, invocation) = reader(&account, &zone, &plugin).await?;
    let capabilities = mail(&cloud);
    capabilities
        .allow_mail_pictures(&invocation, &message, input.for_sender)
        .await
        .map_err(refused)?;
    let view = capabilities
        .mail_view(&invocation, &message, &base(&plugin, &message))
        .await
        .map_err(refused)?;
    shown(view)
}

fn picture_response(media_type: &str, data: Vec<u8>) -> Result<Response> {
    Response::builder()
        .header(header::CONTENT_TYPE, media_type)
        .header(
            header::CONTENT_SECURITY_POLICY,
            "sandbox; default-src 'none'",
        )
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::REFERRER_POLICY, "no-referrer")
        .header("cross-origin-resource-policy", "same-origin")
        .header(header::CACHE_CONTROL, "private, max-age=3600")
        .body(Body::from(data))
        .map_err(|error| laravel::Error::msg(error.to_string()).into())
}

fn pictures() -> Result<&'static Pictures> {
    static PICTURES: OnceLock<Pictures> = OnceLock::new();
    if let Some(found) = PICTURES.get() {
        return Ok(found);
    }
    let made = Pictures::new(&Outbound::default())
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    Ok(PICTURES.get_or_init(|| made))
}

pub(crate) async fn picture(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, message, index)): Params<(String, String, usize)>,
) -> Result<Response> {
    let (cloud, invocation) = reader(&account, &zone, &plugin).await?;
    let _turn = turn_of(account.user.id).await;
    let address = mail(&cloud)
        .mail_remote_picture(&invocation, &message, index)
        .await
        .map_err(refused)?;
    let found = pictures()?
        .fetch(&address)
        .await
        .map_err(|_| Failure::from(laravel::abort(502)))?;
    picture_response(found.media_type, found.data)
}

pub(crate) async fn part(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params((plugin, message, index)): Params<(String, String, usize)>,
) -> Result<Response> {
    let (cloud, invocation) = reader(&account, &zone, &plugin).await?;
    let data = mail(&cloud)
        .mail_inline_picture(&invocation, &message, index)
        .await
        .map_err(refused)?;
    let media_type = sniffed(&data).ok_or_else(missing)?;
    picture_response(media_type, data)
}
