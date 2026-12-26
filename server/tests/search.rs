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
    let root = cloud.files().root(user).await.expect("root");
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from("x"))]);
    let blob = cloud.blobs.store(stream, None, ()).await.expect("blob").0;
    cloud
        .files()
        .put(
            user,
            acloud_core::testing::filing::Put::new(root.node.id, name, blob),
        )
        .await
        .expect("file");
}

async fn complete_answer(app: &Application, session: &TestResponse, query: &str) -> Value {
    let answer = app
        .get(format!("/search?q={query}&longer=true"))
        .with_cookies_from(session)
        .await;
    answer.assert_ok();
    let found = answer.json();
    assert_eq!(found["late"], json!([]));
    found
}

#[laravel::test(app = support::app)]
async fn one_search_answers_files_and_people_for_the_signed_in_person(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    search_file(&app, alice.user.id, "Planung 2026.txt").await;
    let session = sign_in(&app, "alice").await;

    let found = complete_answer(&app, &session, "planung").await;
    assert_eq!(found["files"].as_array().expect("files").len(), 1);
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
    assert_eq!(empty["files"], json!([]));
    app.get("/search?q=planung")
        .header("accept", "application/json")
        .await
        .assert_status(401);
}

#[laravel::test(app = support::app)]
async fn every_way_to_search_counts_toward_one_limit_per_person(app: Application) {
    support::member(&app, "alice", false).await;
    support::member(&app, "bob", false).await;
    let alice = sign_in(&app, "alice").await;
    let bob = sign_in(&app, "bob").await;
    let ways = [
        "/search?q=a",
        "/search/full?q=a",
        "/search/instant?q=a",
        "/search/results?q=a",
    ];

    for (way, left) in ways.into_iter().zip(["599", "598", "597", "596"]) {
        let answer = app.get(way).with_cookies_from(&alice).await;
        answer.assert_header("x-ratelimit-limit", "600");
        answer.assert_header("x-ratelimit-remaining", left);
    }
    let first = app.get("/search?q=a").with_cookies_from(&bob).await;
    first.assert_header("x-ratelimit-remaining", "599");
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
        .get("/search/full?q=planung%20typ:datei&longer=true")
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
        .get("/search/full?q=x&longer=true")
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
        .get("/search?q=planu&mode=instant&longer=true")
        .with_cookies_from(&alice)
        .await
        .json();
    assert_eq!(instant["groups"][0]["hits"][0]["title"], "Planung 2026.txt");
    assert_eq!(instant["files"], json!([]));
    let quick = app
        .get("/search/instant?q=planu&longer=true")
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
        .get("/search/instant?q=planu&longer=true")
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
        .header("accept", "application/json")
        .json(remote(false))
        .await
        .assert_status(422);
    let changed = app
        .put("/admin/search/settings")
        .with_cookies_from(&admin)
        .json(remote(true))
        .await;
    changed.assert_redirect();
    let page = app.get("/admin/search").with_cookies_from(&admin).await;
    page.assert_inertia()
        .equals("settings.embeddings.remote", true)
        .equals("settings.embeddings.model", "text-embedding-3-small");
    let kinds = page
        .assert_inertia()
        .prop("settings.embeddings.kinds")
        .cloned();
    assert!(!format!("{kinds:?}").contains("plugin"), "{kinds:?}");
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
    started.assert_redirect();
    app.get("/admin/search")
        .with_cookies_from(&admin)
        .await
        .assert_inertia()
        .equals("settings.backfill.running", true);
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
