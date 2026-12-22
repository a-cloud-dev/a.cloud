use super::*;

async fn kinds(app: &Application, user: i64) -> Vec<(String, String)> {
    let cloud = app.resolve::<Cloud>().await;
    let mut found: Vec<(String, String)> = cloud
        .notifications
        .list(user, 50)
        .await
        .expect("list")
        .into_iter()
        .filter(|notice| notice.app == "calendar")
        .map(|notice| {
            (
                notice.kind,
                notice.details.0.get("title").cloned().unwrap_or_default(),
            )
        })
        .collect();
    found.reverse();
    found
}

struct Scene {
    alice: i64,
    bob: i64,
    carol: i64,
    alice_session: TestResponse,
    bob_session: TestResponse,
    uid: String,
    sequence: i64,
}

async fn scene(app: &Application) -> Scene {
    let alice = with_email(app, "alice", "alice@example.org").await;
    let bob = with_email(app, "bob", "bob@example.org").await;
    let carol = with_email(app, "carol", "carol@example.org").await;
    let alice_session = sign_in(app, "alice").await;
    let bob_session = sign_in(app, "bob").await;
    let created = create(
        app,
        &alice_session,
        event("Planung", &["bob@example.org"], "public"),
    )
    .await;
    let after = &created["changes"][0]["after"];
    Scene {
        alice,
        bob,
        carol,
        alice_session,
        bob_session,
        uid: after["uid"].as_str().expect("uid").to_owned(),
        sequence: after["sequence"].as_i64().expect("sequence"),
    }
}

fn last(found: &[(String, String)]) -> Option<&str> {
    found.last().map(|item| item.0.as_str())
}

#[laravel::test(app = support::app)]
async fn an_invitation_reaches_the_invitee_and_nobody_else(app: Application) {
    let scene = scene(&app).await;
    assert_eq!(
        kinds(&app, scene.bob).await,
        [("invite".to_owned(), "Planung".to_owned())]
    );
    assert!(
        kinds(&app, scene.alice).await.is_empty(),
        "the organiser is never told about their own change"
    );
    assert!(
        kinds(&app, scene.carol).await.is_empty(),
        "somebody who is not invited hears nothing"
    );
}

#[laravel::test(app = support::app)]
async fn a_change_goes_to_the_invitee_and_the_answer_to_the_organiser(app: Application) {
    let scene = scene(&app).await;
    app.put(format!("/calendar/calendars/personal/events/{}", scene.uid))
        .with_cookies_from(&scene.alice_session)
        .json(json!({ "scope": "all", "patch": { "title": "Planung neu" }, "expectedSequence": scene.sequence }))
        .await
        .assert_ok();
    assert_eq!(last(&kinds(&app, scene.bob).await), Some("update"));
    app.post(format!(
        "/calendar/calendars/personal/events/{}/rsvp",
        scene.uid
    ))
    .with_cookies_from(&scene.bob_session)
    .json(json!({ "status": "accepted" }))
    .await
    .assert_ok();
    assert_eq!(
        kinds(&app, scene.alice).await,
        [("reply".to_owned(), "Planung neu".to_owned())]
    );
    assert_eq!(
        kinds(&app, scene.bob).await.len(),
        2,
        "the person who answered gets no message about it"
    );
    assert!(kinds(&app, scene.carol).await.is_empty());
}

#[laravel::test(app = support::app)]
async fn a_cancellation_goes_to_the_invitee_only(app: Application) {
    let scene = scene(&app).await;
    app.delete(format!(
        "/calendar/calendars/personal/events/{}?scope=all",
        scene.uid
    ))
    .with_cookies_from(&scene.alice_session)
    .await
    .assert_ok();
    assert_eq!(last(&kinds(&app, scene.bob).await), Some("cancel"));
    assert!(kinds(&app, scene.alice).await.is_empty());
    assert!(kinds(&app, scene.carol).await.is_empty());
}
