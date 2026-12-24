use acloud_core::Cloud;
use acloud_core::mail::parse_address;
use axum::http::header;
use laravel::config::Section;
use laravel::prelude::*;

use crate::config::{CloudConfig, MailConfig};
use crate::http::Result;
use crate::support::mail_discovery::{self, Discovery, domain_of_host};

const UNCONFIGURED_HOST: &str = "localhost";
const XML: &str = "application/xml; charset=utf-8";

#[laravel::query]
pub struct Lookup {
    emailaddress: Option<String>,
}

fn domain_of_address(address: &str) -> Option<String> {
    parse_address(address).ok().map(|parsed| parsed.domain)
}

async fn served(cloud: &Cloud, mail: &MailConfig, domain: &str) -> Result<bool> {
    if mail.hostname == UNCONFIGURED_HOST {
        return Ok(false);
    }
    Ok(cloud.mail.serves_domain(domain).await?)
}

fn xml(body: String) -> Response {
    (
        [
            (header::CONTENT_TYPE, XML),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        body,
    )
        .into_response()
}

fn answer(
    cloud_config: &CloudConfig,
    mail: &MailConfig,
    domain: &str,
    render: impl FnOnce(&Discovery<'_>) -> String,
) -> Response {
    let url = laravel::config().app.url.trim_end_matches('/').to_owned();
    let help_url = format!("{url}/account/security");
    xml(render(&Discovery {
        domain,
        product: &cloud_config.product_name,
        mail_host: &mail.hostname,
        help_url: &help_url,
    }))
}

pub async fn thunderbird(
    Query(lookup): Query<Lookup>,
    cloud: Inject<Cloud>,
    mail: Section<MailConfig>,
    cloud_config: Section<CloudConfig>,
    request: Request,
) -> Result<Response> {
    let domain = lookup
        .emailaddress
        .as_deref()
        .and_then(domain_of_address)
        .unwrap_or_else(|| domain_of_host(&request.host(), "autoconfig.").to_ascii_lowercase());
    if !served(&cloud, &mail, &domain).await? {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    Ok(answer(
        &cloud_config,
        &mail,
        &domain,
        mail_discovery::thunderbird,
    ))
}

pub async fn outlook(
    cloud: Inject<Cloud>,
    mail: Section<MailConfig>,
    cloud_config: Section<CloudConfig>,
    request: Request,
) -> Result<Response> {
    let address = request
        .content()
        .and_then(|body| mail_discovery::requested_address(body));
    let Some((address, domain)) =
        address.and_then(|address| domain_of_address(&address).map(|domain| (address, domain)))
    else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    if !served(&cloud, &mail, &domain).await? {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    Ok(answer(&cloud_config, &mail, &domain, |found| {
        mail_discovery::outlook(found, &address)
    }))
}
