use super::people::Person;
use super::place::Door;
use crate::error::{Error, Result};
use crate::smoke::expect;
use crate::smoke::http::Client;
use crate::smoke::steps::status_error;
use serde_json::{Value, json};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub const DOMAIN: &str = "proof.test";
const LONGEST_INSTALL: Duration = Duration::from_secs(900);
const LONGEST_ANSWER: Duration = Duration::from_secs(600);
const BETWEEN: Duration = Duration::from_secs(2);

pub fn install_all(admin: &mut Person, apps: &[&str]) -> Result<()> {
    admin.client = admin.client.clone().waiting_at_most(LONGEST_ANSWER);
    let source = admin
        .client
        .visit("POST", "/admin/store/registries/official/sync", &json!({}))?;
    expect(source.is_success_or_redirect(), || {
        status_error("reading the App Store", &source)
    })?;
    for app in apps {
        install(&mut admin.client, app)?;
        if *app == "mail" {
            settle_mail(&mut admin.client)?;
        }
    }
    Ok(())
}

pub fn install(admin: &mut Client, app: &str) -> Result<()> {
    let begun = Instant::now();
    while begun.elapsed() < LONGEST_INSTALL {
        let Some(offer) = offer_of(admin, app)? else {
            return Ok(());
        };
        if let Some(reason) = offer["blocked"].as_str() {
            return Err(Error::new(format!("{app} cannot be installed: {reason}")));
        }
        let path = format!("/store/apps/{app}/install");
        let reply = admin.fetch("POST", &path, Some(&answer_to(&offer)))?;
        if reply.is_success_or_redirect() {
            return Ok(());
        }
        expect(matches!(reply.status, 409 | 503), || {
            status_error(&format!("installing {app}"), &reply)
        })?;
        sleep(BETWEEN);
    }
    Err(Error::new(format!(
        "{app} is not installed after {} seconds",
        LONGEST_INSTALL.as_secs()
    )))
}

fn offer_of(admin: &mut Client, app: &str) -> Result<Option<Value>> {
    let path = format!("/store/apps/{app}?install=true");
    admin.load_html(&path)?;
    let reply = admin.part(&path, "store/App", "app")?;
    let page = reply.json()?;
    let shown = &page["props"]["app"];
    expect(shown.is_object(), || {
        status_error(&format!("the store does not show {app}"), &reply)
    })?;
    Ok(Some(shown["offer"].clone()).filter(Value::is_object))
}

pub fn answer_to(offer: &Value) -> Value {
    let list = |name: &str| offer[name].as_array().cloned().unwrap_or_default();
    let inner = |name: &str, field: &str| -> Vec<Value> {
        list(name).iter().map(|one| one[field].clone()).collect()
    };
    let choices: Vec<Value> = list("choices")
        .iter()
        .filter_map(|choice| {
            let provider = &choice["candidates"].get(0)?["edge"]["provider"];
            Some(json!({"interface": choice["interface"], "provider": provider}))
        })
        .collect();
    let subscriptions: Vec<Value> = list("subscriptions")
        .iter()
        .filter(|one| one["isAvailable"] == true)
        .map(|one| one["subscription"].clone())
        .collect();
    json!({
        "registryId": offer["registryId"],
        "sha256": offer["sha256"],
        "expectedRevision": offer["revision"],
        "permissions": inner("permissions", "permission"),
        "connections": inner("connections", "edge"),
        "choices": choices,
        "subscriptions": subscriptions,
        "turnOn": offer["turnsOn"],
    })
}

fn settle_mail(admin: &mut Client) -> Result<()> {
    let body = json!({"values": {"domains": DOMAIN}});
    let reply = admin.visit("PUT", "/admin/plugins/mail/component-settings", &body)?;
    expect(reply.is_success_or_redirect(), || {
        status_error("the domain of Mail", &reply)
    })
}

pub fn view(person: &Person, door: Door, path: &str) -> Result<Value> {
    let mut client = person.at(door);
    let mut reply = client.page(path)?;
    if reply.status == 409 {
        client.load_html(path)?;
        reply = client.page(path)?;
    }
    expect(reply.status == 200, || {
        status_error(&format!("GET {path}"), &reply)
    })?;
    let page = reply.json()?;
    if page["props"]["data"].is_object() {
        return Ok(page["props"].clone());
    }
    let state = ["preparing", "outdated", "refused"]
        .into_iter()
        .find(|name| page["props"][*name].is_string())
        .unwrap_or("without data");
    Err(Error::new(format!("GET {path}: the app is {state}")))
}

pub fn call(person: &Person, door: Door, path: &str, body: &Value) -> Result<Value> {
    let reply = person.at(door).call("POST", path, body)?;
    expect(matches!(reply.status, 200 | 204), || {
        status_error(&format!("POST {path}"), &reply)
    })?;
    if reply.body.is_empty() {
        return Ok(Value::Null);
    }
    Ok(reply.json()?["data"].clone())
}

pub fn talk_with(person: &Person, others: &[&Person], key: &str) -> Result<String> {
    let people: Vec<String> = others.iter().map(|one| one.id.to_string()).collect();
    let body = json!({"people": people, "name": "", "key": key});
    let answer = call(person, Door::Front, "/apps/chat/talk", &body)?;
    answer["go"]
        .as_str()
        .map(|path| format!("/apps/chat{path}"))
        .ok_or_else(|| Error::new("Chat did not say where the new talk is"))
}

pub fn say(person: &Person, door: Door, room: &str, text: &str, key: &str) -> Result<()> {
    let body = json!({"text": text, "key": key});
    call(person, door, &format!("{room}/say"), &body).map(drop)
}

pub fn heard(person: &Person, door: Door, room: &str) -> Result<Vec<String>> {
    let props = view(person, door, room)?;
    Ok(texts(&props["data"]["messages"], "text"))
}

pub fn mail_address(person: &Person, door: Door) -> Result<String> {
    let props = view(person, door, "/apps/mail")?;
    props["data"]["frame"]["identities"][0]["address"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| Error::new(format!("{} has no mail address", person.name)))
}

pub fn send_mail(
    person: &Person,
    door: Door,
    (from, to): (&str, &str),
    (subject, key): (&str, &str),
) -> Result<()> {
    let words = json!({"type": "doc", "content": [{"type": "paragraph", "content": [
        {"type": "text", "text": "Written by the load tool."}]}]});
    let body = json!({
        "key": key, "from": from, "to": [{"address": to}], "subject": subject, "body": words,
    });
    call(person, door, "/apps/mail/send", &body).map(drop)
}

pub fn letters(person: &Person, door: Door) -> Result<Vec<(String, u64)>> {
    let mut found = Vec::new();
    let mut path = "/apps/mail?in=all".to_owned();
    for _ in 0..40 {
        let props = view(person, door, &path)?;
        let list = &props["data"]["list"];
        for row in list["rows"].as_array().into_iter().flatten() {
            let subject = row["subject"].as_str().unwrap_or_default().to_owned();
            found.push((subject, row["count"].as_u64().unwrap_or(1)));
        }
        let Some(next) = list["next"].as_str() else {
            break;
        };
        path = format!("/apps/mail?in=all&after={}", encoded(next));
    }
    Ok(found)
}

pub fn encoded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
        out
    })
}

fn texts(list: &Value, field: &str) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one[field].as_str().map(str::to_owned))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offer_is_accepted_as_it_was_shown() {
        let offer = json!({
            "registryId": "official", "sha256": "ab", "revision": 7, "turnsOn": true,
            "permissions": [{"permission": {"capability": "files", "resource": null}}],
            "connections": [{"edge": {"consumer": "chat"}}],
            "choices": [{"interface": "people", "candidates": [{"edge": {"provider": "contacts"}}]},
                        {"interface": "none", "candidates": []}],
            "subscriptions": [{"isAvailable": true, "subscription": {"name": "a"}},
                              {"isAvailable": false, "subscription": {"name": "b"}}],
        });

        let answer = answer_to(&offer);

        assert_eq!(answer["expectedRevision"], 7);
        assert_eq!(
            answer["permissions"],
            json!([{"capability": "files", "resource": null}])
        );
        assert_eq!(answer["connections"], json!([{"consumer": "chat"}]));
        assert_eq!(
            answer["choices"],
            json!([{"interface": "people", "provider": "contacts"}])
        );
        assert_eq!(answer["subscriptions"], json!([{"name": "a"}]));
    }

    #[test]
    fn a_cursor_is_put_into_an_address_safely() {
        assert_eq!(encoded("a b/ü"), "a%20b%2F%C3%BC");
    }
}
