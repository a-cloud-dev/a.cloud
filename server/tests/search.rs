#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn sign_in(app: &Application, login: &str) -> TestResponse {
    let response = app
        .post("/login")
        .form([("login", login), ("password", support::PASSWORD)])
        .await;
    response.assert_authenticated();
    response
}

async fn search_file(app: &Application, user: i64, name: &str) {
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files.root(user).await.expect("root");
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from("x"))]);
    let blob = cloud.files.blobs().store(stream, None).await.expect("blob");
    cloud
        .files
        .put(user, acloud_core::files::Put::new(root.node.id, name, blob))
        .await
        .expect("file");
}

fn event(title: &str, privacy: &str) -> Value {
    json!({
        "calendarId": "personal",
        "fields": {
            "title": title, "description": "", "location": "Berlin", "start": "2026-06-02T09:00:00", "timeZone": "Europe/Berlin",
            "duration": "PT1H", "showWithoutTime": false, "status": "confirmed", "freeBusyStatus": "busy", "privacy": privacy,
            "color": null, "participants": {}, "links": {}, "alerts": [],
            "kind": "event", "bufferBefore": 0, "bufferAfter": 0
        },
        "recurrenceRules": []
    })
}

const ATTEMPTS_ON_A_BUSY_MACHINE: usize = 20;

async fn complete_answer(app: &Application, session: &TestResponse, query: &str) -> Value {
    let mut found = Value::Null;
    for _ in 0..ATTEMPTS_ON_A_BUSY_MACHINE {
        let answer = app
            .get(format!("/search?q={query}"))
            .with_cookies_from(session)
            .await;
        answer.assert_ok();
        found = answer.json();
        if found["late"] == json!([]) {
            break;
        }
    }
    assert_eq!(found["late"], json!([]));
    found
}

#[laravel::test(app = support::app)]
async fn one_search_answers_files_people_and_events_for_the_signed_in_person(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    search_file(&app, alice.user.id, "Planung 2026.txt").await;
    let session = sign_in(&app, "alice").await;
    app.post("/calendar/events")
        .with_cookies_from(&session)
        .json(event("Planung Quartal", "public"))
        .await
        .assert_created();
    app.post("/calendar/events")
        .with_cookies_from(&session)
        .json(event("Planung geheim", "private"))
        .await
        .assert_created();

    let found = complete_answer(&app, &session, "planung").await;
    assert_eq!(found["files"].as_array().expect("files").len(), 1);
    assert_eq!(found["events"].as_array().expect("events").len(), 2);
    assert_eq!(found["people"], json!([]));

    people_and_limits(&app, &session).await;
}

async fn people_and_limits(app: &Application, session: &TestResponse) {
    let people = complete_answer(app, session, "bob").await;
    assert_eq!(people["people"][0]["username"], "bob");
    assert_eq!(people["files"], json!([]));

    let empty = app
        .get("/search?q=")
        .with_cookies_from(session)
        .await
        .json();
    assert_eq!(empty["events"], json!([]));
    app.get("/search?q=planung")
        .header("accept", "application/json")
        .await
        .assert_status(401);
}

#[laravel::test(app = support::app)]
async fn the_calendar_search_names_the_occurrence_and_never_shows_a_strangers_events(
    app: Application,
) {
    support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let alice = sign_in(&app, "alice").await;
    let bob = sign_in(&app, "bob").await;
    app.post("/calendar/events")
        .with_cookies_from(&alice)
        .json(event("Planung Quartal", "public"))
        .await
        .assert_created();

    let mine = app
        .get("/calendar/search?q=berlin&limit=5")
        .with_cookies_from(&alice)
        .await;
    mine.assert_ok();
    let hits = mine.json()["hits"].clone();
    assert_eq!(hits.as_array().expect("hits").len(), 1);
    assert_eq!(hits[0]["event"]["title"], "Planung Quartal");
    assert!(hits[0]["isPast"].is_boolean());
    assert!(hits[0]["occurrence"]["startMs"].is_i64());

    let theirs = app
        .get("/calendar/search?q=planung")
        .with_cookies_from(&bob)
        .await
        .json();
    assert_eq!(theirs["hits"], json!([]));
}

async fn index_everything(app: &Application) {
    let cloud = app.resolve::<Cloud>().await;
    cloud.search.index_now().await.expect("worker");
}

async fn setup_planning(app: &Application) -> (TestResponse, TestResponse) {
    let alice = support::member(app, "alice", false).await;
    support::member(app, "bob", false).await;
    search_file(app, alice.user.id, "Planung 2026.txt").await;
    index_everything(app).await;
    (sign_in(app, "alice").await, sign_in(app, "bob").await)
}

#[laravel::test(app = support::app)]
async fn the_full_search_returns_groups_snippets_facets_and_chips(app: Application) {
    let (alice, _bob) = setup_planning(&app).await;
    let full = app
        .get("/search/full?q=planung%20typ:datei")
        .with_cookies_from(&alice)
        .await;
    full.assert_ok();
    let found = full.json();
    assert_eq!(found["groups"][0]["kind"], "file");
    assert_eq!(found["groups"][0]["hits"][0]["title"], "Planung 2026.txt");
    assert_eq!(found["parsed"][0]["operator"], "typ");
    assert_eq!(found["facets"]["kinds"][0]["kind"], "file");
    assert!(found["tookMs"].is_u64());
    assert_eq!(found["semantic"], false);
    let content = app
        .get("/search/full?q=x")
        .with_cookies_from(&alice)
        .await
        .json();
    let snippet = &content["groups"][0]["hits"][0]["snippet"];
    assert_eq!(snippet["text"], "x");
    assert_eq!(snippet["marks"], json!([[0, 1]]));
}

#[laravel::test(app = support::app)]
async fn instant_search_is_titles_only_and_strangers_and_guests_get_nothing(app: Application) {
    let (alice, bob) = setup_planning(&app).await;
    let theirs = app
        .get("/search/full?q=planung")
        .with_cookies_from(&bob)
        .await
        .json();
    assert_eq!(theirs["groups"], json!([]));
    assert_eq!(theirs["facets"]["kinds"], json!([]));
    assert!(!theirs.to_string().contains("Planung 2026"));
    let instant = app
        .get("/search?q=planu&mode=instant")
        .with_cookies_from(&alice)
        .await
        .json();
    assert_eq!(instant["groups"][0]["hits"][0]["title"], "Planung 2026.txt");
    assert_eq!(instant["files"], json!([]));
    let quick = app
        .get("/search/instant?q=planu")
        .with_cookies_from(&alice)
        .await
        .json();
    let open = quick["groups"][0]["hits"][0]["open"]
        .as_str()
        .expect("open");
    assert!(
        open.starts_with("/files/folders/") && open.contains("?select="),
        "{open}"
    );
    let nothing = app
        .get("/search/instant?q=planu")
        .with_cookies_from(&bob)
        .await
        .json();
    assert_eq!(nothing["groups"], json!([]));
    app.get("/search/full?q=planung")
        .header("accept", "application/json")
        .await
        .assert_status(401);
}

#[laravel::test(app = support::app)]
async fn only_administrators_read_and_change_the_embedding_settings_and_remote_needs_confirmation(
    app: Application,
) {
    support::member(&app, "root", true).await;
    support::member(&app, "alice", false).await;
    let admin = sign_in(&app, "root").await;
    let member = sign_in(&app, "alice").await;
    app.get("/admin/search")
        .with_cookies_from(&member)
        .header("accept", "application/json")
        .await
        .assert_status(403);
    app.get("/admin/search")
        .with_cookies_from(&admin)
        .await
        .assert_inertia()
        .component("admin/Search")
        .equals("settings.embeddings.enabled", false)
        .equals("settings.backlog.dead", 0);
    let remote = |confirmed: bool| {
        json!({"enabled": true, "remote": true, "endpoint": "https://api.example.org/v1",
               "model": "text-embedding-3-small", "confirmRemote": confirmed})
    };
    app.put("/admin/search/settings")
        .with_cookies_from(&admin)
        .json(remote(false))
        .await
        .assert_status(422);
    let changed = app
        .put("/admin/search/settings")
        .with_cookies_from(&admin)
        .json(remote(true))
        .await;
    changed.assert_ok();
    let changed = changed.json();
    assert_eq!(changed["embeddings"]["remote"], true);
    assert_eq!(changed["embeddings"]["model"], "text-embedding-3-small");
    assert!(!changed["embeddings"]["kinds"].to_string().contains("mail"));
    assert!(!changed["embeddings"]["kinds"].to_string().contains("chat"));
}

#[laravel::test(app = support::app)]
async fn only_administrators_start_the_backfill_and_it_reports_running(app: Application) {
    support::member(&app, "root", true).await;
    support::member(&app, "alice", false).await;
    let admin = sign_in(&app, "root").await;
    let member = sign_in(&app, "alice").await;
    app.post("/admin/search/backfill")
        .with_cookies_from(&member)
        .header("accept", "application/json")
        .await
        .assert_status(403);
    let started = app
        .post("/admin/search/backfill")
        .with_cookies_from(&admin)
        .await;
    started.assert_ok();
    assert_eq!(started.json()["backfill"]["running"], true);
}

#[laravel::test(app = support::app)]
async fn opening_the_search_address_in_a_browser_shows_the_search_page_and_the_palette_still_gets_json(
    app: Application,
) {
    support::member(&app, "alice", false).await;
    let session = sign_in(&app, "alice").await;

    app.get("/search?q=Bericht&kinds=file")
        .with_cookies_from(&session)
        .header("accept", "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8")
        .await
        .assert_redirect_to("/search/results?q=Bericht&kinds=file");

    let palette = app
        .get("/search?q=Bericht&mode=instant")
        .with_cookies_from(&session)
        .header("accept", "application/json")
        .await;
    palette.assert_ok();
    assert!(palette.json()["files"].is_array());

    app.get("/search/results?q=Bericht")
        .with_cookies_from(&session)
        .header("accept", "text/html")
        .await
        .assert_ok();
}

#[laravel::test(app = support::app)]
async fn office_search_results_open_the_editor(app: Application) {
    let member = support::member(&app, "alice", false).await;
    search_file(&app, member.user.id, "Roadmap.PPTX").await;
    index_everything(&app).await;
    let session = sign_in(&app, "alice").await;
    for url in ["/search/instant?q=roadmap", "/search/full?q=roadmap"] {
        let response = app.get(url).with_cookies_from(&session).await.json();
        let hit = &response["groups"][0]["hits"][0];
        assert_eq!(hit["title"], "Roadmap.PPTX");
        assert_eq!(hit["open"], format!("/office/{}", hit["id"]));
    }
}
