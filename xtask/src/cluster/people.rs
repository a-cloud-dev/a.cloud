use super::compose::Compose;
use super::place::{Door, address, client};
use crate::error::{Error, Result};
use crate::smoke::expect;
use crate::smoke::http::Client;
use crate::smoke::steps::status_error;
use serde_json::{Value, json};

const ADMINISTRATOR: &str = "proof-admin";

#[derive(Clone)]
pub struct Person {
    pub number: usize,
    pub name: String,
    pub id: i64,
    pub client: Client,
}

pub fn name_of(number: usize) -> String {
    if number == 0 {
        ADMINISTRATOR.to_owned()
    } else {
        format!("person-{number:04}")
    }
}

impl Person {
    pub fn sign_in(compose: &Compose, number: usize, door: Door) -> Result<Self> {
        let mut client = client(door, number);
        client.load_html("/login")?;
        let name = name_of(number);
        let body = json!({"login": name, "password": compose.setting("PEOPLE_PASSWORD")?, "remember": false});
        let reply = client.visit("POST", "/login", &body)?;
        expect(reply.is_success_or_redirect(), || {
            status_error(&format!("signing in {name}"), &reply)
        })?;
        client.load_html("/account")?;
        let account = client.page("/account")?;
        let id = account.json()?["props"]["me"]["id"]
            .as_i64()
            .ok_or_else(|| Error::new(format!("{name} is not signed in")))?;
        Ok(Self {
            number,
            name,
            id,
            client,
        })
    }

    pub fn at(&self, door: Door) -> Client {
        self.client.elsewhere(&address(door))
    }

    pub fn for_syncing(&mut self) -> Result<Client> {
        let reply = self
            .client
            .fetch("POST", "/account/apps", Some(&json!({"name": "proof"})))?;
        let secret = reply.json()?["secret"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| Error::new(status_error("POST /account/apps", &reply)))?;
        let mut sync = client(Door::Front, self.number);
        sync.use_basic_auth(&self.name, &secret);
        Ok(sync)
    }

    pub fn own_folder(&mut self) -> Result<i64> {
        let page = self.client.page("/files")?.json()?;
        page["props"]["view"]["folder"]["id"]
            .as_i64()
            .ok_or_else(|| Error::new("GET /files has no props.view.folder.id"))
    }

    pub fn put_file(&self, door: Door, folder: i64, name: &str, bytes: Vec<u8>) -> Result<i64> {
        let path = format!("/files?parentId={folder}&name={name}&onConflict=replace");
        let reply = self.at(door).upload(&path, bytes)?;
        expect(matches!(reply.status, 200 | 201), || {
            status_error("PUT /files", &reply)
        })?;
        reply.json()?["id"]
            .as_i64()
            .ok_or_else(|| Error::new("PUT /files returned no id"))
    }
}

pub fn set_up_first(compose: &Compose) -> Result<()> {
    let mut client = client(Door::Front, 0);
    let page = client.load_html("/setup")?;
    if page.status != 200 {
        return Ok(());
    }
    let body = json!({
        "username": ADMINISTRATOR,
        "displayName": "Proof",
        "password": compose.setting("PEOPLE_PASSWORD")?,
    });
    let reply = client.visit("POST", "/setup", &body)?;
    expect(reply.is_success_or_redirect(), || {
        status_error("POST /setup", &reply)
    })
}

pub fn invite(compose: &Compose, wanted: usize) -> Result<usize> {
    let mut made = 0;
    let password = compose.setting("PEOPLE_PASSWORD")?.to_owned();
    let mut admin = Person::sign_in(compose, 0, Door::Front)?;
    for number in 1..=wanted {
        let name = name_of(number);
        if is_known(&mut admin.client, &name)? {
            continue;
        }
        let body = json!({"username": name, "displayName": name, "password": password});
        let mut reply = admin.client.visit("POST", "/admin/users", &body)?;
        if !reply.is_success_or_redirect() {
            admin = Person::sign_in(compose, 0, Door::Front)?;
            reply = admin.client.visit("POST", "/admin/users", &body)?;
        }
        expect(reply.is_success_or_redirect(), || {
            status_error(&format!("creating {name}"), &reply)
        })?;
        made += 1;
    }
    Ok(made)
}

fn is_known(admin: &mut Client, name: &str) -> Result<bool> {
    let reply = admin.fetch("GET", &format!("/share-targets?q={name}"), None)?;
    let found: Value = reply.json()?;
    Ok(found["people"]
        .as_array()
        .is_some_and(|people| people.iter().any(|one| one["username"] == name)))
}
