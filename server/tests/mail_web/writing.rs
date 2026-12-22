use acloud_core::Cloud;
use acloud_core::mail::{MailboxMessage, Role};
use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::mail_web::world::{fields, send_as, setup, stored};

async fn text_of(cloud: &Cloud, message: &MailboxMessage) -> String {
    String::from_utf8_lossy(&cloud.mail.raw(&message.blob).await.expect("raw")).to_lowercase()
}

#[laravel::test(app = crate::support::app)]
async fn sending_delivers_locally_queues_remote_mail_and_keeps_a_copy_with_bcc(app: Application) {
    let s = setup(&app).await;
    let body = json!({ "bcc": ["dave@far.example"], "subject": "Plans" });
    let note = Attachment::from_data(b"note".to_vec(), "note.txt");
    let form = [(
        "fields",
        fields("alice@here.example", "bob@here.example", body),
    )];
    app.post("/mail/send")
        .acting_as(&s.alice)
        .attach("files[]", note)
        .form(form)
        .await
        .assert_no_content();
    let received = stored(&s.cloud, s.bob.user.id, Role::Inbox).await;
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].subject, "Plans");
    assert!(received[0].has_attachment);
    assert!(
        !text_of(&s.cloud, &received[0])
            .await
            .contains("dave@far.example")
    );
    let copy = stored(&s.cloud, s.alice.user.id, Role::Sent).await;
    assert!(
        text_of(&s.cloud, &copy[0])
            .await
            .contains("dave@far.example")
    );
    let queued = s.cloud.mail.claim_due(10).await.expect("queue");
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0].recipients[0].address, "dave@far.example");
}

#[laravel::test(app = crate::support::app)]
async fn drafts_are_replaced_when_saved_again_and_sending_a_reply_threads_it(app: Application) {
    let s = setup(&app).await;
    let save = |extra: Value| {
        app.post("/mail/drafts").acting_as(&s.alice).form([(
            "fields",
            fields("alice@here.example", "bob@here.example", extra),
        )])
    };
    let first = save(json!({})).await;
    first.assert_ok();
    let second = save(json!({ "draft": first.json()["draft"], "subject": "Edited" })).await;
    second.assert_ok();
    let drafts = stored(&s.cloud, s.alice.user.id, Role::Drafts).await;
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].subject, "Edited");
    let answer = json!({ "replyTo": { "mailboxId": s.inbox, "uid": s.uid }, "draft": second.json()["draft"], "subject": "Re: Quarterly report" });
    send_as(
        &app,
        &s.alice,
        "alice@here.example",
        "carol@elsewhere.example",
        answer,
    )
    .await
    .assert_no_content();
    let thread = app
        .get(format!("/mail?thread={}", s.thread))
        .acting_as(&s.alice)
        .await;
    thread
        .assert_inertia()
        .has_count("thread.messages", 2)
        .equals("thread.messages.0.answered", true);
    assert!(
        stored(&s.cloud, s.alice.user.id, Role::Drafts)
            .await
            .is_empty()
    );
}

#[laravel::test(app = crate::support::app)]
async fn a_person_cannot_send_as_another_address(app: Application) {
    let s = setup(&app).await;
    app.post("/mail/send")
        .acting_as(&s.bob)
        .header("Accept", "application/json")
        .form([(
            "fields",
            fields("alice@here.example", "bob@here.example", json!({})),
        )])
        .await
        .assert_status(422);
    app.post("/mail/send")
        .acting_as(&s.bob)
        .header("Accept", "application/json")
        .form([(
            "fields",
            fields("bob@here.example", "not an address", json!({})),
        )])
        .await
        .assert_status(422);
}
