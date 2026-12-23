#![expect(clippy::unwrap_used)]

use std::sync::Arc;

use acloud_core::capabilities::{
    CallBlobs, Capabilities, Invocation, MailAddressee, MailDraft, Principal, SendRequest,
};
use acloud_core::mail::{AddressKind, Query};
use acloud_core::testing::{
    TestDatabase, create_database, refuse_outbox_finish, restart_after_refused_finish,
};
use acloud_core::users::NewUser;
use acloud_core::{Cloud, CloudConfig};
use acloud_mail::submission::Submission;

async fn person(cloud: &Cloud, domain: i64, name: &str) -> i64 {
    let id = cloud
        .users
        .create(NewUser {
            username: name.into(),
            display_name: name.into(),
            email: None,
            password: format!("{name}-test-password-7"),
            is_admin: false,
            quota_bytes: None,
        })
        .await
        .unwrap()
        .id;
    cloud
        .mail
        .add_address(domain, name, id, AddressKind::Primary)
        .await
        .unwrap();
    id
}

fn invocation(user: i64) -> Invocation {
    Invocation {
        scope: "main".into(),
        generation: 1,
        tenant: "main".into(),
        plugin: "mail".into(),
        digest: "test".into(),
        principal: Principal::User(user),
    }
}

async fn count(cloud: &Cloud, user: i64, mailbox: &str) -> usize {
    let mailbox = cloud.mail.mailbox_named(user, mailbox).await.unwrap().id;
    cloud
        .mail
        .search(user, Some(mailbox), &Query::default())
        .await
        .unwrap()
        .len()
}

fn to_ben_in_blind_copy() -> SendRequest {
    SendRequest {
        draft: MailDraft {
            identity: "ann@example.test".into(),
            bcc: vec![MailAddressee {
                name: String::new(),
                address: "ben@example.test".into(),
            }],
            subject: "Hello".into(),
            text: "Hi".into(),
            ..MailDraft::default()
        },
        replaces: None,
        key: "one".into(),
        send_at: None,
        undo_seconds: 0,
    }
}

async fn open(dir: &std::path::Path) -> (TestDatabase, Cloud) {
    let database = create_database(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let cloud = Cloud::open(&CloudConfig {
        database_url: database.url.clone(),
        data: dir.to_path_buf(),
        max_connections: 5,
        app_key: "a key only of the tests".to_owned(),
    })
    .await
    .unwrap();
    (database, cloud)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_due_message_is_delivered_filed_as_sent_and_leaves_the_drafts() {
    let dir = tempfile::tempdir().unwrap();
    let (_database, cloud) = open(dir.path()).await;
    let domain = cloud.mail.add_domain("example.test").await.unwrap().id;
    let (ann, ben) = (
        person(&cloud, domain, "ann").await,
        person(&cloud, domain, "ben").await,
    );
    let capabilities = Capabilities::new(cloud.db.clone())
        .with_blobs(cloud.blobs.clone())
        .with_mail(cloud.mail.clone());
    let invocation = invocation(ann);
    let request = to_ben_in_blind_copy();
    capabilities
        .send_mail(&invocation, &request, &CallBlobs::default())
        .await
        .unwrap();
    assert_eq!(count(&cloud, ann, "Drafts").await, 1);
    let submission = Submission::new(cloud.clone(), "example.test", Arc::new(|_| None), 10, 10);

    let first = submission.send_due().await.unwrap();
    let second = submission.send_due().await.unwrap();

    assert_eq!((first, second), (1, 0));
    assert_eq!(count(&cloud, ben, "INBOX").await, 1);
    assert_eq!(count(&cloud, ann, "Sent").await, 1);
    assert_eq!(count(&cloud, ann, "Drafts").await, 0);
    let sent = capabilities
        .mail_submissions(&invocation, &[])
        .await
        .unwrap();
    assert_eq!(sent[0].state, "sent");
    assert_eq!(sent[0].statuses, ["delivered"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_send_cut_off_before_it_was_noted_is_repeated_without_a_second_copy() {
    let dir = tempfile::tempdir().unwrap();
    let (_database, cloud) = open(dir.path()).await;
    let domain = cloud.mail.add_domain("example.test").await.unwrap().id;
    let (ann, ben) = (
        person(&cloud, domain, "ann").await,
        person(&cloud, domain, "ben").await,
    );
    let capabilities = Capabilities::new(cloud.db.clone())
        .with_blobs(cloud.blobs.clone())
        .with_mail(cloud.mail.clone());
    let mut request = to_ben_in_blind_copy();
    request.draft.to = vec![MailAddressee {
        name: String::new(),
        address: "cleo@elsewhere.test".into(),
    }];
    capabilities
        .send_mail(&invocation(ann), &request, &CallBlobs::default())
        .await
        .unwrap();
    let submission = Submission::new(cloud.clone(), "example.test", Arc::new(|_| None), 10, 10);

    refuse_outbox_finish(&cloud.owner).await.unwrap();
    assert!(submission.send_due().await.is_err());
    restart_after_refused_finish(&cloud.owner).await.unwrap();
    assert_eq!(submission.send_due().await.unwrap(), 1);

    assert_eq!(cloud.mail.claim_due(10).await.unwrap().len(), 1);
    assert_eq!(count(&cloud, ben, "INBOX").await, 1);
    assert_eq!(count(&cloud, ann, "Sent").await, 1);
    let sent = capabilities
        .mail_submissions(&invocation(ann), &[])
        .await
        .unwrap();
    assert_eq!(sent[0].state, "sent");
}
