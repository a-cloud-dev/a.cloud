use laravel::testing::prelude::*;
use serde_json::json;

use crate::mail_web::world::{post_json, send_as, setup};

#[laravel::test(app = crate::support::app)]
async fn a_person_never_reads_or_changes_the_mail_of_another(app: Application) {
    let s = setup(&app).await;
    let bob = &s.bob;
    let (inbox, uid) = (s.inbox, s.uid);
    for path in [
        format!("/mail/folders/{inbox}"),
        format!("/mail/messages/{inbox}/{uid}/remote?src=https://tracker.example/p.gif"),
        format!("/mail/messages/{inbox}/{uid}/attachments/1"),
    ] {
        app.get(path).acting_as(bob).await.assert_not_found();
    }
    let flags = json!({ "mailboxId": inbox, "uids": [uid], "threadId": null, "flag": "seen", "value": true });
    post_json(&app, bob, "/mail/messages/flags", flags)
        .await
        .assert_not_found();
    let delete = json!({ "mailboxId": inbox, "uids": [uid], "threadId": null, "to": "delete" });
    post_json(&app, bob, "/mail/messages/move", delete)
        .await
        .assert_not_found();
    let own = app
        .get(format!("/mail?thread={}", s.thread))
        .acting_as(bob)
        .await;
    own.assert_inertia()
        .missing("thread.messages")
        .has_count("list.rows", 0);
    let search = app.get("/mail/search?q=Quarterly").acting_as(bob).await;
    search.assert_inertia().has_count("list.rows", 0);
    let reference = json!({ "mailboxId": inbox, "uid": uid });
    for extra in [
        json!({ "replyTo": reference }),
        json!({ "source": reference, "keep": [1] }),
    ] {
        send_as(&app, bob, "bob@here.example", "bob@here.example", extra)
            .await
            .assert_not_found();
    }
    let discard = json!({ "draft": reference });
    send_as(&app, bob, "bob@here.example", "alice@here.example", discard)
        .await
        .assert_no_content();
    assert!(
        s.cloud
            .mail
            .message(s.alice.user.id, inbox, uid)
            .await
            .is_ok()
    );
}
