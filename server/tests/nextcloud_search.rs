#![expect(clippy::expect_used)]

use acloud_core::Cloud;
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, Terms};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support;

const PROVIDERS: &str = "/ocs/v2.php/search/providers";

struct Phone<'a> {
    app: &'a Application,
    authorization: String,
    alice: i64,
    bob: i64,
    docs: i64,
    share: i64,
}

impl Phone<'_> {
    async fn get(&self, below: &str) -> TestResponse {
        self.app
            .get(format!("{PROVIDERS}{below}"))
            .header("authorization", &self.authorization)
            .header("OCS-APIREQUEST", "true")
            .await
    }

    async fn page(&self, query: &str) -> Value {
        let below = format!("/files/search?format=json&{query}");
        let answer = self.get(&below).await;
        answer.assert_ok();
        answer.json()["ocs"]["data"].clone()
    }
}

async fn folder(cloud: &Cloud, person: i64, parent: Option<i64>, name: &str) -> i64 {
    let files = cloud.files();
    let parent = match parent {
        Some(parent) => parent,
        None => files.root(person).await.expect("root").node.id,
    };
    let made = files.create_dir(person, parent, name).await;
    made.expect("folder").node.id
}

async fn two_people(app: &Application) -> Phone<'_> {
    let alice = support::member(app, "alice", false).await;
    let bob = support::member(app, "bob", false).await.user.id;
    let secret = support::app_password(app, &alice).await;
    let alice = alice.user.id;
    let cloud = app.resolve::<Cloud>().await;
    let docs = folder(&cloud, alice, None, "Docs").await;
    for number in 1..=6 {
        folder(&cloud, alice, Some(docs), &format!("Plan {number}")).await;
    }
    let given = folder(&cloud, bob, None, "Common").await;
    folder(&cloud, bob, Some(given), "Plan of both").await;
    folder(&cloud, bob, None, "Plan of bob alone").await;
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: None,
    };
    let shares = cloud.shares();
    let shared = shares.create(bob, given, Grantee::Person(alice), terms);
    let share = shared.await.expect("share").id;

    Phone {
        app,
        authorization: support::basic("alice", &secret),
        alice,
        bob,
        docs,
        share,
    }
}

fn titles(page: &Value) -> Vec<&str> {
    let entries = page["entries"].as_array().expect("entries");
    entries
        .iter()
        .filter_map(|entry| entry["title"].as_str())
        .collect()
}

#[laravel::test(app = support::app)]
async fn the_apps_find_own_and_shared_files_page_by_page(app: Application) {
    let phone = two_people(&app).await;
    let first = phone.page("term=plan&limit=5").await;
    assert_eq!(first["isPaginated"], true);
    assert_eq!(first["cursor"], 5);
    let last = phone.page("term=plan&limit=5&cursor=5").await;
    assert_eq!(last["isPaginated"], false);
    assert_eq!(last["cursor"], Value::Null);

    let mut found = [titles(&first), titles(&last)].concat();
    found.sort_unstable();
    let expected = [
        "Plan 1",
        "Plan 2",
        "Plan 3",
        "Plan 4",
        "Plan 5",
        "Plan 6",
        "Plan of both",
    ];
    assert_eq!(found, expected);
}

#[laravel::test(app = support::app)]
async fn an_answer_has_all_that_the_apps_read(app: Application) {
    let phone = two_people(&app).await;
    let providers = phone.get("?format=json").await.json();
    let files = &providers["ocs"]["data"][0];
    assert_eq!(files["id"], "files");
    assert!(files["name"].is_string() && files["order"].is_i64());

    let shared = phone.page("term=of+both").await;
    let entry = &shared["entries"][0];
    assert_eq!(entry["attributes"]["path"], "/Common/Plan of both");
    assert_eq!(entry["subline"], "Common");
    let id = entry["attributes"]["fileId"].as_str().expect("a number");
    let url = entry["resourceUrl"].as_str().expect("an address");
    assert!(url.ends_with(&format!("/files/folders/{id}")), "{url}");
    assert!(entry["thumbnailUrl"].is_string() && entry["icon"].is_string());
    assert_eq!(entry["rounded"], false);
}

#[laravel::test(app = support::app)]
async fn the_name_is_in_the_language_of_the_person_and_else_english(
    app: Application,
) -> acloud_base::Result<()> {
    let phone = two_people(&app).await;
    let cloud = app.resolve::<Cloud>().await;
    for (language, name) in [("", "Files"), ("de", "Dateien"), ("en", "Files")] {
        let profiles = &cloud.profiles;
        profiles.remember_language(phone.alice, language).await?;

        let providers = phone.get("?format=json").await.json();
        assert_eq!(providers["ocs"]["data"][0]["name"], name, "{language:?}");
        assert_eq!(phone.page("term=plan").await["name"], name, "{language:?}");
    }
    Ok(())
}

#[laravel::test(app = support::app)]
async fn what_is_not_asked_well_is_refused(app: Application) {
    let phone = two_people(&app).await;
    for below in [
        "/files/search?format=json&term=",
        "/files/search?format=json",
        "/mail/search?format=json&term=plan",
    ] {
        phone.get(below).await.assert_status(400);
    }
    let all = phone.page("term=plan&limit=100000&cursor=none").await;
    assert_eq!(titles(&all).len(), 7);
    let beyond = phone.page("term=plan&cursor=4000000000").await;
    assert!(titles(&beyond).is_empty());

    let stranger = Phone {
        authorization: support::basic("alice", "wrong"),
        ..phone
    };
    stranger.get("?format=json").await.assert_status(401);
}

#[laravel::test(app = support::app)]
async fn what_is_in_the_trash_or_no_longer_shared_is_not_found(app: Application) {
    let phone = two_people(&app).await;
    let cloud = app.resolve::<Cloud>().await;
    let ended = cloud.shares().delete(phone.bob, phone.share).await;
    ended.expect("the share ends");
    let mine = phone.page("term=plan&limit=25").await;
    assert_eq!(titles(&mine).len(), 6);
    assert!(!titles(&mine).contains(&"Plan of both"));

    let trashed = cloud.files().trash(phone.alice, phone.docs).await;
    trashed.expect("trash");
    let none = phone.page("term=plan&limit=25").await;
    assert_eq!(titles(&none), Vec::<&str>::new());
}

fn left(answer: &TestResponse) -> Option<u32> {
    let left = answer.headers().get("x-ratelimit-remaining")?;
    left.to_str().ok()?.parse().ok()
}

#[laravel::test(app = support::app)]
async fn one_counter_limits_the_search_of_a_person_in_the_web_and_in_the_apps(app: Application) {
    let _clock = app.freeze_time();
    let alice = support::member(&app, "alice", false).await;
    let secret = support::app_password(&app, &alice).await;
    let bob = support::member(&app, "bob", false).await;
    let from_the_web =
        async |account| left(&app.get("/search?query=plan").acting_as(account).await);
    let from_an_app = async || {
        let found = app
            .get(format!("{PROVIDERS}/files/search?format=json&term=plan"))
            .header("authorization", support::basic("alice", &secret))
            .await;
        found.assert_header("x-ratelimit-limit", "600");
        left(&found)
    };

    assert_eq!(from_an_app().await, Some(599));
    assert_eq!(from_the_web(&alice).await, Some(598));
    assert_eq!(from_an_app().await, Some(597));
    assert_eq!(from_the_web(&bob).await, Some(599));
}
