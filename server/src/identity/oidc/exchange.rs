use acloud_outbound::Client;
use laravel::http::client::reqwest::{Method, header::ACCEPT};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::bounded::JSON;
use super::discovery::Discovery;
use super::{OidcError, bounded};

#[derive(Deserialize)]
pub struct TokenResponse {
    pub access_token: Option<String>,
    pub id_token: Option<String>,
}

pub struct CodeGrant<'a> {
    pub client_id: &'a str,
    pub secret: Option<&'a str>,
    pub code: &'a str,
    pub redirect_uri: &'a str,
    pub verifier: &'a str,
}

pub async fn redeem(
    http: &Client,
    discovery: &Discovery,
    grant: &CodeGrant<'_>,
) -> Result<TokenResponse, OidcError> {
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", grant.code),
        ("redirect_uri", grant.redirect_uri),
        ("code_verifier", grant.verifier),
    ];
    let mut request = http
        .request(Method::POST, &discovery.token_endpoint)
        .map_err(|error| OidcError::Provider(error.to_string()))?
        .header(ACCEPT, JSON);
    match (grant.secret, uses_basic(discovery)) {
        (Some(secret), true) => {
            request = request.basic_auth(form_encode(grant.client_id), Some(form_encode(secret)));
        }
        (Some(secret), false) => {
            form.push(("client_id", grant.client_id));
            form.push(("client_secret", secret));
        }
        (None, _) => form.push(("client_id", grant.client_id)),
    }
    let response = request.form(&form).send().await.map_err(|error| {
        OidcError::Provider(format!("the token endpoint could not be reached: {error}"))
    })?;
    let response = bounded::read(response, "the token response").await?;
    if !response.successful() {
        let body: Value = response.json().unwrap_or(Value::Null);
        let reason = body
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        return Err(OidcError::Provider(format!(
            "the provider refused the code with HTTP {} ({reason})",
            response.status()
        )));
    }
    response
        .json()
        .map_err(|_| OidcError::Provider("the token response is not valid".to_owned()))
}

pub async fn userinfo(
    http: &Client,
    discovery: &Discovery,
    access_token: &str,
) -> Result<Map<String, Value>, OidcError> {
    let Some(endpoint) = discovery.userinfo_endpoint.as_deref() else {
        return Ok(Map::new());
    };
    let response = bounded::asked(http, endpoint)
        .map_err(|error| OidcError::Provider(error.to_string()))?
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|error| {
            OidcError::Provider(format!("the user info could not be fetched: {error}"))
        })?;
    let response = bounded::read(response, "the user info").await?;
    if !response.successful() {
        return Err(OidcError::Provider(
            "the user info request was refused".to_owned(),
        ));
    }
    let body: Value = response
        .json()
        .map_err(|_| OidcError::Provider("the user info is not valid".to_owned()))?;
    Ok(body.as_object().cloned().unwrap_or_default())
}

fn uses_basic(discovery: &Discovery) -> bool {
    let methods = &discovery.token_endpoint_auth_methods_supported;
    methods.is_empty() || methods.iter().any(|method| method == "client_secret_basic")
}

fn form_encode(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}
