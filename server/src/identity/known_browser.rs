use acloud_base::secret::random_token;
use acloud_core::Cloud;
use acloud_core::identity::Place;
use laravel::cookie::Cookie;
use laravel::http::{Request, Response};
use laravel::prelude::*;

use super::login::Arrival;

const HANDED_OUT: &str = "browser_to_hand_out";
const NAME: &str = "acloud_browser";
const HOST_NAME: &str = "__Host-acloud_browser";
const SECRET_LENGTH: usize = 48;
const KEPT_FOR_DAYS: i64 = 90;

fn cookie_name() -> &'static str {
    if laravel::config().session.secure == Some(true) {
        HOST_NAME
    } else {
        NAME
    }
}

pub fn of(request: &Request) -> Option<String> {
    request.cookie(cookie_name()).filter(|secret| {
        secret.len() == SECRET_LENGTH && secret.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

pub fn places(arrival: &Arrival) -> Vec<Place> {
    let browser = arrival.browser.as_deref().map(Place::browser);
    browser
        .into_iter()
        .chain(Place::network(&arrival.ip))
        .collect()
}

pub async fn know(
    session: &Session,
    cloud: &Cloud,
    arrival: &Arrival,
    user_id: i64,
) -> acloud_base::Result<()> {
    let secret = match &arrival.browser {
        Some(presented) if !is_spent(cloud, user_id, presented).await? => presented.clone(),
        _ => random_token(SECRET_LENGTH),
    };
    let places: Vec<Place> = [Place::browser(&secret)]
        .into_iter()
        .chain(Place::network(&arrival.ip))
        .collect();
    cloud.identity.guesses.know(user_id, &places).await?;
    session.put(HANDED_OUT, secret);
    Ok(())
}

async fn is_spent(cloud: &Cloud, user_id: i64, secret: &str) -> acloud_base::Result<bool> {
    let place = Place::browser(secret);
    cloud.identity.guesses.has_forgotten(user_id, &place).await
}

pub fn hand_out(session: &Session, response: Response) -> Response {
    let Some(secret) = session.pull::<String>(HANDED_OUT) else {
        return response;
    };
    let cookie = Cookie::new(cookie_name(), secret).max_age(KEPT_FOR_DAYS.days());
    response.with_cookie(cookie)
}
