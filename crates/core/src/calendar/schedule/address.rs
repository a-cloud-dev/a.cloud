use crate::users::User;
use acloud_ical::{Node, Prop};

const PRINCIPAL_MARKERS: [&str; 2] = ["/principals/users/", "principal:principals/users/"];

pub fn key_of(value: &str) -> Option<String> {
    let text = value.trim();
    let lower = text.to_lowercase();
    if let Some(email) = lower.strip_prefix("mailto:") {
        return (!email.is_empty()).then(|| format!("mailto:{email}"));
    }
    for marker in PRINCIPAL_MARKERS {
        if let Some((_, rest)) = lower.split_once(marker) {
            let name = rest.trim_end_matches('/');
            return (!name.is_empty() && !name.contains('/')).then(|| format!("user:{name}"));
        }
    }
    None
}

pub fn plain(value: &str) -> String {
    let text = value.trim();
    if text
        .get(..7)
        .is_some_and(|head| head.eq_ignore_ascii_case("mailto:"))
    {
        return text[7..].to_owned();
    }
    key_of(text)
        .and_then(|key| key.strip_prefix("user:").map(str::to_owned))
        .unwrap_or_else(|| text.to_owned())
}

pub fn full(plain: &str) -> String {
    let text = plain.trim();
    if text.contains(['@', ':', '/']) {
        format!("mailto:{text}")
    } else {
        format!("principal:principals/users/{text}")
    }
}

pub fn is_one_of(plain: &str, keys: &[String]) -> bool {
    key_of(&full(plain)).is_some_and(|key| keys.contains(&key))
}

pub fn keys_of_user(user: &User) -> Vec<String> {
    let mut keys = vec![format!("user:{}", user.username.to_lowercase())];
    if let Some(email) = user.email.as_deref().filter(|email| !email.is_empty()) {
        keys.push(format!("mailto:{}", email.to_lowercase()));
    }
    keys
}

pub fn organizer(node: &Node) -> Option<&Prop> {
    node.get("ORGANIZER")
}

pub fn attendees(node: &Node) -> impl Iterator<Item = &Prop> {
    node.all("ATTENDEE")
}

pub fn is_client_scheduled(prop: &Prop) -> bool {
    prop.param("SCHEDULE-AGENT")
        .is_some_and(|agent| matches!(agent.to_ascii_uppercase().as_str(), "CLIENT" | "NONE"))
}
