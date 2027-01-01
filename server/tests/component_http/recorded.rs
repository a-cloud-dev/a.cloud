use std::collections::{BTreeMap, BTreeSet};

use acloud_api::{ROUTES, Trail};
use acloud_apps::management::Owned;
use acloud_base::Ask;
use acloud_base::audit::{Filter, Recorded, search};
use acloud_core::Cloud;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::managed::EVERYTHING;
use crate::component_http::recorded_leaving::{calls_of_deletions, is_no_end};
use crate::component_http::store_authors::{asked_about, with_an_author};
use crate::component_http::store_world::{REGISTRY, Release, Shelf, release};
use crate::component_http::world::World;
use crate::helpers::logo;

const PLUGIN: &str = "gallery";
const BROWSER: &str = "A browser of mine";
const HOST: &str = "tracker.example.org";
const PAGE: &str = r#"{"name":"Gallery","icon":"folder","nav":[]}"#;
const SECTIONS: &str = "[[opens]]\nextensions = [\"docx\"]\npath = \"/open/{file}\"\nwrite = true\n\
    [[begins]]\nwhat = \"event\"\nicon = \"calendar\"\npath = \"/new\"\n\
    names = { en = \"Create event\" }\ntakes = { title = \"line\" }\n\
    [servers.requests]\nwhy = { en = \"Sends your web requests\" }\n";

pub(super) struct Call {
    route: &'static str,
    path: String,
    body: Vec<u8>,
}

fn call(route: &'static str, body: &Value) -> Call {
    Call {
        path: route
            .split_once(' ')
            .map_or(route, |(_, path)| path)
            .replace("{id}", PLUGIN),
        body: body.to_string().into_bytes(),
        route,
    }
}

const READS_ALL: &str = "[[reads_all]]\nkinds = [\"application/pdf\"]\n\
    why = { en = \"Shows your documents\" }\n";

fn app_with_everything() -> Release {
    let mut release = release(PLUGIN, "1.0.0", Fixture::Gallery);
    release.scopes = r#""acloud:platform/files", "acloud:platform/servers""#;
    release.sections = Box::leak(format!("{SECTIONS}{READS_ALL}").into_boxed_str());
    release.assets.push(("page/page.js", b"export {}".to_vec()));
    release.assets.push(("page/page.json", PAGE.into()));
    release
}

fn rule(name: &str) -> Value {
    json!({
        "name": name, "description": "", "effect": "deny", "actions": ["files.share.link"],
        "principal": null, "scope": null, "condition": "always", "conditionRole": null,
        "enabled": true
    })
}

fn of_reading(route: &'static str, body: &Value) -> Call {
    let at = call(route, body);
    Call {
        path: at.path.replace("{plugin}", PLUGIN),
        ..at
    }
}

fn calls_of_apps() -> Vec<Call> {
    let of = json!({ "host": HOST, "port": 8443 });
    let server = json!({ "need": "requests", "host": HOST, "port": 8443, "inNetwork": false,
        "ca": null });
    let opens = json!({ "extension": "docx", "isDefault": true });
    let begins = json!({ "what": "event", "isDefault": true });
    let agreed = json!({ "allow": true, "kinds": ["application/pdf"], "withShared": false });
    vec![
        call("PUT /admin/plugins/{id}/component-servers", &server),
        call("PUT /admin/plugins/{id}/component-servers/network", &of),
        call("DELETE /admin/plugins/{id}/component-servers", &of),
        call("PUT /admin/apps/{id}/opens", &opens),
        call("PUT /admin/apps/{id}/begins", &begins),
        of_reading("PUT /account/app-files/{plugin}/reading", &agreed),
        of_reading("DELETE /account/app-files/{plugin}/reading", &Value::Null),
    ]
}

fn calls_of_settings() -> Vec<Call> {
    let search = json!({ "enabled": true, "remote": true, "endpoint": "https://api.example.org/v1",
        "model": "text-embedding-3-small", "confirmRemote": true });
    let mail = json!({ "host": "smtp.example.org", "port": 587, "username": "", "password": null,
        "sender": "cloud@example.org" });
    let picture = Call {
        body: logo(),
        ..call("POST /admin/settings/logo", &Value::Null)
    };
    vec![
        call("PUT /admin/search/settings", &search),
        call(
            "PUT /admin/settings",
            &json!({ "name": "Our cloud", "language": "de",
            "startPage": "home", "linksEnabled": true, "linkExpiryDays": 0, "linkPasswordRequired": false,
            "nextcloudClients": true }),
        ),
        picture,
        call("DELETE /admin/settings/logo", &Value::Null),
        call("PUT /admin/sending", &mail),
        call("DELETE /admin/sending", &Value::Null),
    ]
}

fn calls_of_a_registry() -> [Call; 2] {
    let token = json!({ "token": "read-me-7" });
    [
        call("PUT /admin/store/registries/{id}/token", &token),
        call("DELETE /admin/store/registries/{id}/token", &Value::Null),
    ]
    .map(|call| Call {
        path: call.path.replace(PLUGIN, REGISTRY),
        ..call
    })
}

async fn calls_of_rules(world: &World) -> Vec<Call> {
    let cloud = world.app.resolve::<Cloud>().await;
    let rules = cloud.iam.list_rules(&cloud.by(world.admin.user.id)).await;
    let own = rules.expect("rules").into_iter();
    let made = own
        .filter(|rule| rule.builtin.is_none())
        .map(|rule| rule.id);
    let id = made.max().expect("a rule");
    let at = |call: Call| Call {
        path: format!("/admin/iam/rules/{id}"),
        ..call
    };
    vec![
        at(call("PUT /admin/iam/rules/{id}", &rule("Renamed"))),
        at(call("DELETE /admin/iam/rules/{id}", &Value::Null)),
    ]
}

pub(super) struct Person {
    pub call: Call,
    pub object: (&'static str, String),
}

pub(super) fn on(route: &'static str, id: &str, body: &Value) -> Call {
    let at = call(route, body);
    Call {
        path: route
            .split_once(' ')
            .map_or(route, |(_, path)| path)
            .replace("{id}", id),
        ..at
    }
}

pub(super) async fn recorded_on(world: &World, person: Person) -> (String, String) {
    let route = person.call.route;
    let (row, called) = is_recorded(world, person.call).await;
    let found = (row.object_type.as_str(), &row.object_label);
    assert_eq!(found, (person.object.0, &person.object.1), "{route}");
    (row.object_id, called)
}

async fn calls_of_groups(world: &World) -> BTreeSet<String> {
    let member = &world.member.user;
    let group = || ("group", "Editors".to_owned());
    let made = Person {
        call: call("POST /admin/groups", &json!({ "name": "Editors" })),
        object: group(),
    };
    let (id, first) = recorded_on(world, made).await;
    let number: i64 = id.parse().expect("a group");
    let members = json!({ "userIds": [member.id] });
    let groups = json!({ "groupIds": [number] });
    let person = member.id.to_string();
    let later = [
        Person {
            call: on("PUT /admin/groups/{id}/members", &id, &members),
            object: group(),
        },
        Person {
            call: on("PUT /admin/users/{id}/groups", &person, &groups),
            object: ("user", member.username.clone()),
        },
        Person {
            call: on("DELETE /admin/groups/{id}", &id, &Value::Null),
            object: group(),
        },
    ];
    let mut called = BTreeSet::from([first]);
    for one in later {
        called.insert(recorded_on(world, one).await.1);
    }
    called
}

async fn calls_of_invitations(world: &World) -> BTreeSet<String> {
    let invited = || ("invitation", "new@example.org".to_owned());
    let body = json!({ "email": "new@example.org", "displayName": "New", "groupIds": [],
        "quotaBytes": null, "validDays": 7 });
    let made = Person {
        call: call("POST /admin/invitations", &body),
        object: invited(),
    };
    let (id, first) = recorded_on(world, made).await;
    let revoked = Person {
        call: on("DELETE /admin/invitations/{id}", &id, &Value::Null),
        object: invited(),
    };
    BTreeSet::from([first, recorded_on(world, revoked).await.1])
}

async fn calls_of_managers(world: &World) -> BTreeSet<String> {
    let manager = "terraform-prod";
    let key = world.manager_key(manager, &EVERYTHING, json!({})).await;
    world.taken_by(&key, Owned::App(PLUGIN)).await;
    world.taken_by(&key, Owned::Source(REGISTRY)).await;
    let off = json!({ "reason": "leaks", "withdraw": { "kind": "app" } });
    let back = json!({ "manager": manager });
    let of_source = |route: &'static str, body: &Value| on(route, REGISTRY, body);
    let first = vec![
        call("POST /admin/apps/{id}/emergency", &off),
        call("DELETE /admin/apps/{id}/emergency", &Value::Null),
        call("DELETE /admin/apps/{id}/management", &Value::Null),
        call("PUT /admin/apps/{id}/management", &back),
        of_source(
            "DELETE /admin/store/registries/{id}/management",
            &Value::Null,
        ),
        of_source("PUT /admin/store/registries/{id}/management", &back),
    ];
    let mut called = BTreeSet::new();
    for one in first {
        called.insert(is_recorded(world, one).await.1);
    }
    called.extend(calls_with_a_key(world, &key).await);
    world.stuck(manager, "stuck").await;
    let end = "DELETE /admin/managers/{id}/runs/{set}";
    let mut stuck = on(end, manager, &Value::Null);
    stuck.path = stuck.path.replace("{set}", "stuck");
    called.insert(is_recorded(world, stuck).await.1);
    let end = "DELETE /admin/managers/{id}/management";
    called.insert(is_recorded(world, on(end, manager, &Value::Null)).await.1);
    called.insert(call_of_a_pool(world).await);
    let another = json!({ "manager": manager, "name": "second", "abilities": ["apps:read"],
        "days": 30 });
    let (made, route) = is_recorded(world, call("POST /admin/managers/keys", &another)).await;
    called.insert(route);
    let end = "PUT /admin/managers/keys/{id}/end";
    let why = json!({ "reason": "lost" });
    let ended = on(end, &made.details["id"], &why);
    called.insert(is_recorded(world, ended).await.1);
    called
}

async fn call_of_a_pool(world: &World) -> String {
    let manager = "terraform-pools";
    let abilities = ["apps:read", "apps:write", "pools:write"];
    let key = world.manager_key(manager, &abilities, json!({})).await;
    let wanted = json!({ "set": "main", "pools": { "talk": { "servers": 1 } } });
    world.applied(&key, &wanted).await;
    let end = format!("/admin/managers/{manager}/management");
    assert!(world.admin_send("DELETE", &end, json!({})).await.0 < 400);
    let back = json!({ "manager": manager });
    let allow = on("PUT /admin/pools/{id}/management", "talk", &back);
    is_recorded(world, allow).await.1
}

async fn calls_with_a_key(world: &World, key: &str) -> BTreeSet<String> {
    let adopt = "POST /manage/v1/adopt";
    let taken = json!({ "set": "main", "sources": [], "apps": [PLUGIN] });
    is_recorded_for_a_key(world, key, call(adopt, &taken)).await;
    let (_, mut wanted) = world.ask(key, "/manage/v1/state").await;
    assert_eq!(wanted["apps"][PLUGIN]["enabled"], false, "{wanted}");
    wanted["apps"][PLUGIN]["enabled"] = json!(true);
    let (status, plan) = world
        .tell(key, "/manage/v1/plan", json!({ "wanted": wanted }))
        .await;
    assert_eq!(status, 200, "{plan}");
    let apply = "POST /manage/v1/apply";
    let body = json!({ "wanted": wanted, "seen": plan["seen"] });
    is_recorded_for_a_key(world, key, call(apply, &body)).await;
    BTreeSet::from([adopt.to_owned(), apply.to_owned()])
}

async fn is_recorded_for_a_key(world: &World, key: &str, call: Call) {
    let expected = written_by_the_core()[call.route];
    let before = newest(world, 1).await[0].id;
    let body = serde_json::from_slice(&call.body).expect("a body");
    let (status, answer) = world.tell(key, &call.path, body).await;
    assert!(status < 400, "{} {status} {answer}", call.route);
    let written = newest(world, 20).await.into_iter();
    let written: Vec<_> = written.filter(|row| row.id > before).collect();
    assert!(
        written.iter().any(|row| row.action == expected),
        "{} left no {expected}: {written:?}",
        call.route
    );
    let by_the_key = |row: &Recorded| format!("{row:?}").contains("terraform-prod");
    assert!(written.iter().all(by_the_key), "{written:?}");
}

pub async fn newest(world: &World, count: u16) -> Vec<Recorded> {
    let cloud = world.app.resolve::<Cloud>().await;
    let filter = Filter::default();
    let mut connection = cloud.base.connection().await.expect("connection");
    let ask = Ask::first(count);
    let found = search(&mut connection, &filter, &ask);
    found.await.expect("audit events").items
}

fn written_by_the_core() -> BTreeMap<String, &'static str> {
    ROUTES
        .iter()
        .filter_map(|route| match route.trail {
            Some(Trail::ByCore { action, .. }) => {
                Some((format!("{} {}", route.method, route.path), action))
            }
            _ => None,
        })
        .collect()
}

async fn is_recorded(world: &World, call: Call) -> (Recorded, String) {
    let written = written_by_the_core();
    let expected = written.get(call.route).copied();
    assert!(expected.is_some(), "{} is not excused", call.route);
    let before = newest(world, 1).await[0].id;
    let path = call.path.as_str();
    let request = match call.route.split_once(' ').map(|(method, _)| method) {
        Some("PUT") => world.app.put(path),
        Some("DELETE") => world.app.delete(path),
        _ => world.app.post(path),
    };
    let is_json = serde_json::from_slice::<Value>(&call.body).is_ok();
    let kind = if is_json {
        "application/json"
    } else {
        "image/png"
    };
    let response = request
        .acting_as(&world.admin)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .header("user-agent", BROWSER)
        .header("content-type", kind)
        .header("accept", "application/json")
        .body(call.body)
        .await;
    let status = response.status().as_u16();
    assert!(status < 400, "{} {status} {}", call.route, response.text());
    let written = newest(world, 5).await.into_iter();
    let written = written.filter(|row| row.id > before);
    let mut written: Vec<_> = written.filter(is_no_end).collect();
    let actions: Vec<&str> = written.iter().map(|row| row.action.as_str()).collect();
    assert_eq!(actions, expected.as_slice(), "{}", call.route);
    let row = written.remove(0);
    assert_eq!(row.actor_id, Some(world.admin.user.id));
    assert_eq!(row.user_agent, BROWSER, "{}", call.route);
    (row, call.route.to_owned())
}

#[tokio::test]
async fn every_excused_change_leaves_the_row_of_the_core() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[app_with_everything()]);
    with_an_author(&shelf, PLUGIN, "1.0.0");
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    let mut called = BTreeSet::new();
    let mut first = calls_of_apps();
    first.extend(calls_of_settings());
    first.push(call("POST /admin/iam/rules", &rule("No links")));
    first.extend(calls_of_a_registry());
    let accepted = asked_about(&world, &shelf, PLUGIN).await;
    first.push(call("POST /admin/apps/{id}/author", &accepted));

    for one in first {
        called.insert(is_recorded(&world, one).await.1);
    }
    for one in calls_of_rules(&world).await {
        called.insert(is_recorded(&world, one).await.1);
    }
    called.extend(calls_of_groups(&world).await);
    called.extend(calls_of_invitations(&world).await);
    called.extend(calls_of_deletions(&world).await);
    world.turn_off(PLUGIN).await;
    called.extend(calls_of_managers(&world).await);

    let excused: BTreeSet<String> = written_by_the_core().into_keys().collect();
    assert_eq!(called, excused, "an excused route was not called");
}
