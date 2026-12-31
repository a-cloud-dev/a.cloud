use std::time::{Duration, Instant};

use acloud_core::Cloud;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::chain::restrict;
use crate::component_http::fixtures::Fixture;
use crate::component_http::world::{self, World};

const PAGE: &str = r#"{"name":"Today","icon":"folder","nav":[]}"#;
const HOUR: i64 = 3_600_000_000;
const SHORT: Duration = Duration::from_secs(20);

async fn installed(apps: &[(&'static str, Fixture)]) -> World {
    let world = World::new().await;
    let files: [(&str, &[u8]); 2] = [
        ("page/page.js", b"export {}"),
        ("page/page.json", PAGE.as_bytes()),
    ];
    let mut artifacts = Vec::new();
    for (id, fixture) in apps {
        let package = world::package(id, "1.0.0", *fixture, "", &files);
        let (status, body) = world.submit(id, "1.0.0", &package).await;
        assert_eq!(status, 200, "{body}");
        let desired = format!("/admin/plugins/{id}/component-desired");
        let (status, body) = world
            .admin_send("PUT", &desired, json!({ "enabled": true }))
            .await;
        assert_eq!(status, 302, "{body}");
        let digest = acloud_plugins::sha256_hex(&package);
        artifacts.push(json!({ "plugin": id, "digest": digest }));
    }
    let switch = json!({ "artifacts": artifacts, "expectedRevision": world.revision().await });
    let (status, body) = world
        .admin_send("POST", "/admin/plugins/components/activate", switch)
        .await;
    assert_eq!(status, 302, "{body}");
    world
}

async fn agenda(world: &World, path: &str, zone: &str) -> Vec<Value> {
    let answer = world
        .app
        .get(path)
        .acting_as(&world.member)
        .header("x-acloud-zone", zone)
        .header("x-inertia", "true")
        .header("x-inertia-version", version(world).await)
        .header("x-inertia-partial-component", "home/Home")
        .header("x-inertia-partial-data", "agenda")
        .await;
    answer.assert_ok();
    let page: Value = serde_json::from_str(&answer.text()).expect("a page");
    assert!(page["props"].get("home").is_none(), "{page}");
    page["props"]["agenda"].as_array().expect("a list").clone()
}

async fn version(world: &World) -> String {
    let page = world.app.get("/home").acting_as(&world.member).await;
    page.assert_ok();
    page.assert_inertia()
        .component("home/Home")
        .missing("agenda");
    let html = page.text();
    let found = html.split(r#""version":""#).nth(1).expect("a version");
    found.split('"').next().expect("its end").to_owned()
}

fn named(entries: &[Value]) -> Vec<(&str, &str)> {
    entries
        .iter()
        .map(|entry| {
            (
                entry["app"].as_str().expect("the app"),
                entry["title"].as_str().expect("the title"),
            )
        })
        .collect()
}

fn span(entries: &[Value]) -> (i64, i64) {
    let title = entries
        .iter()
        .find_map(|entry| entry["title"].as_str()?.split_once(" to "))
        .expect("the asked time");
    (
        title.0.parse().expect("a start"),
        title.1.parse().expect("an end"),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn the_start_page_asks_every_app_and_waits_for_none_that_fails() {
    let world = installed(&[
        ("good", Fixture::Today),
        ("stuck", Fixture::StuckToday),
        ("refusing", Fixture::RefusingToday),
        ("crashing", Fixture::CrashingToday),
        ("also-good", Fixture::Today),
    ])
    .await;

    let begun = Instant::now();
    let entries = agenda(&world, "/home", "admin").await;
    let took = begun.elapsed();
    let twice = Instant::now();
    agenda(&world, "/home", "admin").await;

    assert!(took < SHORT && twice.elapsed() < SHORT, "{took:?}");
    let apps: std::collections::BTreeSet<_> =
        named(&entries).into_iter().map(|(app, _)| app).collect();
    assert_eq!(
        apps.into_iter().collect::<Vec<_>>(),
        ["also-good", "good"],
        "{entries:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_entry_leads_into_its_own_app_and_the_list_is_in_order() {
    let world = installed(&[("good", Fixture::Today)]).await;

    let entries = agenda(&world, "/home", "admin").await;

    let (start, end) = span(&entries);
    assert_eq!(end - start, 24 * HOUR);
    let titles: Vec<_> = named(&entries)
        .into_iter()
        .map(|(_, title)| title)
        .collect();
    let asked = format!("{start} to {end}");
    assert_eq!(
        titles[..5],
        [&asked, "since yesterday", "early", "late", "more 0"]
    );
    assert!(!titles.contains(&"tomorrow") && !titles.contains(&"climbs"));
    assert!(!titles.contains(&"elsewhere") && !titles.contains(&" "));
    assert!(titles.len() <= 20, "{titles:?}");
    assert_eq!(entries[0]["href"], "/apps/good");
    assert_eq!(entries[0]["startsAt"], Value::Null);
    assert_eq!(entries[0]["detail"], "a detail");
    assert_eq!(entries[1]["isOngoing"], true);
    assert_eq!(entries[2]["href"], "/apps/good/early");
    assert_eq!(entries[2]["startsAt"], (start + 8 * HOUR) / 1_000_000);
    assert_eq!(entries[2]["isOngoing"], false);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_day_is_the_one_of_the_person() {
    let world = installed(&[("good", Fixture::Today)]).await;
    let hour_of = |entries: Vec<Value>| (span(&entries).0 / HOUR).rem_euclid(24);

    let browser = agenda(&world, "/home?tz=Asia/Kolkata", "admin").await;
    let unknown = agenda(&world, "/home?tz=Nowhere/Land", "admin").await;
    let cloud = world.app.resolve::<Cloud>().await;
    let member = world.member.user.id;
    let kept = cloud.profiles.set_time_zone(member, "Asia/Tokyo").await;
    kept.expect("a time zone");
    let profile = agenda(&world, "/home?tz=Asia/Kolkata", "admin").await;

    assert_eq!(span(&browser).0.rem_euclid(24 * HOUR), 18 * HOUR + HOUR / 2);
    assert_eq!(hour_of(unknown), 0);
    assert_eq!(hour_of(profile), 15);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_the_person_may_not_open_is_not_asked() {
    let world = installed(&[("good", Fixture::Today), ("kept", Fixture::Today)]).await;
    let apps = |entries: &[Value]| {
        let mut apps: Vec<_> = named(entries)
            .into_iter()
            .map(|(app, _)| app.to_owned())
            .collect();
        apps.sort();
        apps.dedup();
        apps
    };
    assert_eq!(
        apps(&agenda(&world, "/home", "public").await),
        ["good", "kept"]
    );

    restrict(&world, "kept").await;

    assert_eq!(apps(&agenda(&world, "/home", "public").await), ["good"]);
}
