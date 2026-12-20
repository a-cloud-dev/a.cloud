#![expect(dead_code, clippy::expect_used)]

mod support;

use acloud_core::wiki::{Grantee, Role, SpaceFields, SpaceStarter, blank_document};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

struct Wiki {
    space: i64,
    home: i64,
}

async fn team_space(app: &Application, owner: i64, key: &str) -> Wiki {
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let fields = SpaceFields {
        key: key.to_owned(),
        name: format!("Space {key}"),
        color: "#1a73e8".to_owned(),
        ..SpaceFields::default()
    };
    let space = cloud
        .wiki
        .create_space(owner, &fields, SpaceStarter::Blank, "en")
        .await
        .expect("space");
    Wiki {
        space: space.id,
        home: space.home_page_id.expect("home"),
    }
}

fn document(text: &str) -> Value {
    let mut model = blank_document();
    model["doc"]["content"] =
        json!([{"type": "paragraph", "content": [{"type": "text", "text": text}]}]);
    model
}

#[laravel::test(app = support::suite_app)]
async fn members_browse_spaces_and_read_pages_as_inertia_pages(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let wiki = team_space(&app, alice.user.id, "ENG").await;

    app.get("/wiki")
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("wiki/Home")
        .equals("home.spaces.0.key", "ENG");
    app.get(format!("/wiki/pages/{}", wiki.home))
        .acting_as(&alice)
        .await
        .assert_ok()
        .assert_inertia()
        .component("wiki/Page")
        .equals("page.title", "Home")
        .equals("space.key", "ENG")
        .has("tree.0.title");
    app.get("/wiki/spaces/ENG")
        .acting_as(&alice)
        .await
        .assert_redirect_to(format!("/wiki/pages/{}", wiki.home));
}

#[laravel::test(app = support::suite_app)]
async fn strangers_get_no_page_no_search_hit_and_no_tree(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let wiki = team_space(&app, alice.user.id, "SEC").await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    cloud
        .wiki
        .publish(
            alice.user.id,
            wiki.home,
            None,
            Some(document("zebrafinch plans")),
            None,
            "",
        )
        .await
        .expect("publish");

    app.get(format!("/wiki/pages/{}", wiki.home))
        .acting_as(&bob)
        .await
        .assert_not_found();
    app.get(format!("/wiki/spaces/{}/tree", wiki.space))
        .acting_as(&bob)
        .await
        .assert_not_found();
    let found = app.get("/wiki/find?q=zebrafinch").acting_as(&bob).await;
    found.assert_ok();
    assert_eq!(found.json(), json!([]));
    let global = app.get("/search?q=zebrafinch").acting_as(&bob).await;
    global.assert_ok();
    assert_eq!(global.json()["pages"], json!([]));
    let mine = app.get("/search?q=zebrafinch").acting_as(&alice).await;
    assert_eq!(mine.json()["pages"].as_array().expect("pages").len(), 1);
}

#[laravel::test(app = support::suite_app)]
async fn drafts_save_over_json_and_a_stale_publish_is_refused_with_412(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let wiki = team_space(&app, alice.user.id, "DOC").await;
    let page = format!("/wiki/pages/{}", wiki.home);

    app.put(format!("{page}/draft"))
        .acting_as(&alice)
        .json(json!({"title": "Plan", "model": document("first")}))
        .await
        .assert_ok();
    app.post(format!("{page}/publish"))
        .acting_as(&alice)
        .json(json!({"title": "Plan", "model": document("first"), "expectedVersion": null, "summary": "one"}))
        .await
        .assert_ok();
    app.post(format!("{page}/publish"))
        .acting_as(&alice)
        .json(json!({"title": "Plan", "model": document("second"), "expectedVersion": 0, "summary": "stale"}))
        .await
        .assert_status(412);
    app.get(format!("{page}/history"))
        .acting_as(&alice)
        .await
        .assert_inertia()
        .component("wiki/History")
        .has("versions.0.number");
}

#[laravel::test(app = support::suite_app)]
async fn viewers_cannot_write_or_comment(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let wiki = team_space(&app, alice.user.id, "VIEW").await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    cloud
        .wiki
        .set_space_grant(
            alice.user.id,
            wiki.space,
            &Grantee::User(bob.user.id),
            Some(Role::View),
        )
        .await
        .expect("grant");
    let page = format!("/wiki/pages/{}", wiki.home);

    app.get(&page).acting_as(&bob).await.assert_ok();
    app.put(format!("{page}/draft"))
        .acting_as(&bob)
        .json(json!({"title": "x", "model": document("x")}))
        .await
        .assert_forbidden();
    app.post(format!("{page}/comments"))
        .acting_as(&bob)
        .from(&page)
        .json(json!({"parentId": null, "body": "hello", "anchor": null}))
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::suite_app)]
async fn a_space_with_its_optional_fields_left_empty_is_created(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    app.post("/wiki/spaces")
        .acting_as(&alice)
        .json(json!({"key": "PROD", "name": "Produkt", "description": "", "emoji": "", "color": "", "starter": "blank"}))
        .await
        .assert_redirect_to("/wiki/spaces/PROD");
}

#[laravel::test(app = support::suite_app)]
async fn a_document_sent_as_text_keeps_the_spaces_around_its_inline_nodes(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let wiki = team_space(&app, alice.user.id, "SPC").await;
    let page = format!("/wiki/pages/{}", wiki.home);
    let mut model = document("Ship ");
    model["doc"]["content"][0]["content"] = json!([
        {"type": "text", "text": "Ship "},
        {"type": "due", "attrs": {"date": "2026-12-24"}},
        {"type": "text", "text": " "}
    ]);

    app.post(format!("{page}/publish"))
        .acting_as(&alice)
        .json(json!({"title": "Plan", "model": model.to_string(), "expectedVersion": null, "summary": " one "}))
        .await
        .assert_ok();
    let stored = app
        .get(format!("{page}/versions/2"))
        .acting_as(&alice)
        .await;
    let content = &stored.json()["model"]["doc"]["content"][0]["content"];
    assert_eq!(content[0]["text"], "Ship ");
    assert_eq!(content[2]["text"], " ");
}
