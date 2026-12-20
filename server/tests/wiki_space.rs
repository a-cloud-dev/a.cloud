#![expect(dead_code, clippy::expect_used)]

mod support;

use acloud_core::wiki::{Grantee, RestrictionSet, SpaceFields, SpaceStarter, blank_document};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn document(text: &str) -> Value {
    let mut model = blank_document();
    model["doc"]["content"] =
        json!([{"type": "paragraph", "content": [{"type": "text", "text": text}]}]);
    model
}

async fn space_with_pages(app: &Application, owner: i64, key: &str) -> (i64, i64, i64) {
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let fields = SpaceFields {
        key: key.to_owned(),
        name: format!("Team {key}"),
        color: "#1a73e8".to_owned(),
        ..SpaceFields::default()
    };
    let space = cloud
        .wiki
        .create_space(owner, &fields, SpaceStarter::Blank, "en")
        .await
        .expect("space");
    let open = cloud
        .wiki
        .create_page(owner, space.id, None, "Open page", None, "en")
        .await
        .expect("page");
    cloud
        .wiki
        .publish(owner, open, None, Some(document("visible words")), None, "")
        .await
        .expect("publish");
    let secret = cloud
        .wiki
        .create_page(owner, space.id, None, "Secret page", None, "en")
        .await
        .expect("page");
    cloud
        .wiki
        .publish(
            owner,
            secret,
            None,
            Some(document("hidden words")),
            None,
            "",
        )
        .await
        .expect("publish");
    (space.id, open, secret)
}

#[laravel::test(app = support::suite_app)]
async fn watching_a_space_is_a_toggle_only_members_can_use(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let (space, _, _) = space_with_pages(&app, alice.user.id, "WSP").await;
    app.put(format!("/wiki/spaces/{space}/watch"))
        .acting_as(&bob)
        .json(json!({"on": true, "emoji": null}))
        .await
        .assert_not_found();
    app.put(format!("/wiki/spaces/{space}/watch"))
        .acting_as(&alice)
        .json(json!({"on": true, "emoji": null}))
        .await
        .assert_redirect();
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    assert!(
        cloud
            .wiki
            .space(alice.user.id, space)
            .await
            .expect("space")
            .watching
    );
}

#[laravel::test(app = support::suite_app)]
async fn a_space_exports_as_one_pdf_for_readers_without_restricted_pages(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let carol = support::member(&app, "carol", false).await;
    let (space, _, secret) = space_with_pages(&app, alice.user.id, "WPD").await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    cloud
        .wiki
        .set_space_grant(
            alice.user.id,
            space,
            &Grantee::User(bob.user.id),
            Some(acloud_core::wiki::Role::View),
        )
        .await
        .expect("grant");
    cloud
        .wiki
        .set_restrictions(
            alice.user.id,
            secret,
            &RestrictionSet {
                view: vec![Grantee::User(alice.user.id)],
                edit: vec![],
            },
        )
        .await
        .expect("restrict");
    let mine = app
        .get(format!("/wiki/spaces/{space}/export.pdf"))
        .acting_as(&alice)
        .await;
    mine.assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header_contains("content-disposition", "attachment");
    assert!(mine.text().starts_with("%PDF-1.5"));
    let theirs = app
        .get(format!("/wiki/spaces/{space}/export.pdf"))
        .acting_as(&bob)
        .await;
    theirs.assert_ok();
    assert!(theirs.text().starts_with("%PDF-1.5"));
    assert!(mine.text().len() > theirs.text().len());
    app.get(format!("/wiki/spaces/{space}/export.pdf"))
        .acting_as(&carol)
        .await
        .assert_not_found();
}

#[laravel::test(app = support::suite_app)]
async fn templates_are_renamed_over_http_by_editors_only(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let bob = support::member(&app, "bob", false).await;
    let (space, open, _) = space_with_pages(&app, alice.user.id, "WTP").await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let template = cloud
        .wiki
        .save_as_template(alice.user.id, open, "First", "")
        .await
        .expect("template");
    let path = format!("/wiki/spaces/{space}/templates/{template}");
    app.put(&path)
        .acting_as(&bob)
        .json(json!({"title": "Hijacked", "description": ""}))
        .await
        .assert_not_found();
    app.put(&path)
        .acting_as(&alice)
        .json(json!({"title": "Second", "description": "Renamed"}))
        .await
        .assert_redirect();
    let listed = cloud
        .wiki
        .templates(alice.user.id, space, "en")
        .await
        .expect("templates");
    assert!(listed.iter().any(|entry| entry.title == "Second"));
}
