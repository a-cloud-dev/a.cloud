use std::collections::BTreeMap;

use acloud_api::{OutgoingServerView, OutgoingTestView};
use acloud_base::Tx;
use acloud_base::audit::{self, Outcome};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_mail::{Server, clear_server, parse_address, set_server};
use laravel::inertia::{self, Page};
use laravel::mail::{self, Message};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::http::{Failure, Result};
use crate::identity::vault;
use crate::support::Account;
use crate::support::by::Operator;
use crate::support::props::lazy_page;

const MAX_HOST: usize = 253;

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ServerForm {
    #[validate(required.message("required"), max_length(253).message("max_length::max"))]
    host: String,
    #[validate(min_value(1).message("min_value::min"))]
    port: u16,
    #[validate(max_length(255).message("max_length::max"))]
    username: Option<String>,
    #[validate(max_length(1024).message("max_length::max"))]
    password: Option<String>,
    #[validate(required.message("required"), max_length(320).message("max_length::max"))]
    sender: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ServerTest {
    #[validate(required.message("required"), max_length(320).message("max_length::max"))]
    to: String,
}

fn view(stored: &Server) -> OutgoingServerView {
    OutgoingServerView {
        host: stored.host.clone(),
        port: stored.port,
        username: stored.username.clone(),
        has_password: stored.password_sealed.is_some(),
        sender: stored.sender.clone(),
    }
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

fn checked_address(address: &str, field: &'static str) -> Result<String> {
    parse_address(address.trim()).map_err(|_| Failure::invalid(field, "invalid"))
}

fn sealed_password(
    given: Option<&str>,
    username: &str,
    kept: Option<String>,
) -> Result<Option<String>> {
    if username.is_empty() {
        return Ok(None);
    }
    let sealed = match given.map(str::trim).filter(|text| !text.is_empty()) {
        Some(password) => Some(vault::seal(password)?),
        None => kept,
    };
    sealed
        .map(Some)
        .ok_or_else(|| Failure::invalid("password", "required"))
}

async fn stored_server(cloud: &Cloud) -> Result<Option<Server>> {
    Ok(acloud_mail::server(&mut *cloud.connection().await?).await?)
}

pub async fn show(cloud: Inject<Cloud>) -> Result<Page> {
    Ok(inertia::render(
        "admin/Sending",
        lazy_page(&["server"], sending_data(Cloud::clone(&cloud))),
    ))
}

async fn sending_data(cloud: Cloud) -> Result<Value> {
    let server = stored_server(&cloud).await?.as_ref().map(view);

    Ok(json!({ "server": server }))
}

async fn note(tx: &mut Tx, by: &By<'_>, action: &str, server: Option<&Server>) -> Result<()> {
    by.administering(tx.conn().await?).await?;
    let details = server.map(|server| {
        BTreeMap::from([
            ("host".to_owned(), server.host.clone()),
            ("port".to_owned(), server.port.to_string()),
            ("sender".to_owned(), server.sender.clone()),
        ])
    });
    let event = by
        .event(action, Outcome::Ok)
        .about("settings", "", "")
        .with(details.unwrap_or_default());
    Ok(audit::record(tx, &[event]).await?)
}

pub async fn update(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    form: ValidRequest<ServerForm>,
) -> Result<Redirect> {
    let (form, arrived) = form.into_parts();
    let operator = Operator::arrived(&account, &arrived);
    let host = checked_host(&form.host)?;
    let username = form.username.as_deref().unwrap_or_default().trim();
    let kept = stored_server(&cloud)
        .await?
        .filter(|stored| stored.username == username && stored.host == host)
        .and_then(|stored| stored.password_sealed);
    let stored = Server {
        host,
        port: form.port,
        username: username.to_owned(),
        password_sealed: sealed_password(form.password.as_deref(), username, kept)?,
        sender: checked_address(&form.sender, "sender")?,
    };
    let mut tx = cloud.base.begin();
    note(
        &mut tx,
        &operator.by(&cloud),
        "admin.sending.set",
        Some(&stored),
    )
    .await?;
    set_server(&mut tx, &stored).await?;
    tx.commit().await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    cloud: Inject<Cloud>,
    arrived: Request,
) -> Result<Redirect> {
    let operator = Operator::arrived(&account, &arrived);
    let mut tx = cloud.base.begin();
    let stored = acloud_mail::server(tx.conn().await?).await?;
    note(
        &mut tx,
        &operator.by(&cloud),
        "admin.sending.remove",
        stored.as_ref(),
    )
    .await?;
    clear_server(&mut tx).await?;
    tx.commit().await?;

    Ok(Redirect::back())
}

pub async fn test(cloud: Inject<Cloud>, Valid(form): Valid<ServerTest>) -> Result<Redirect> {
    let to = checked_address(&form.to, "to")?;
    let server = stored_server(&cloud)
        .await?
        .ok_or_else(|| Failure::invalid("server", "required"))?;
    let name = laravel::config().app.name.clone();
    let message = Message::new()
        .from(server.sender)
        .subject(format!("Test message from {name}"))
        .text("The server can send messages.");
    let sent = mail::to(to).send(message).await;

    let result = OutgoingTestView {
        ok: sent.is_ok(),
        message: sent
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default(),
    };
    inertia::flash("sendingTest", result)?;

    Ok(Redirect::back())
}
