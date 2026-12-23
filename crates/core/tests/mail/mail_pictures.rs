use acloud_core::capabilities::{Capabilities, CapabilityError, Invocation, Principal};
use acloud_core::mail::{AppendOptions, Role};
use bytes::Bytes;
use sqlx::PgPool;

use super::support::{self, World};

const BASE: &str = "/plugin-mail/inbox/1";
const NEWS: &str = "From: News <News@Sender.example>\r\nSubject: s\r\nContent-Type: text/html\r\n\r\n\
<img src=\"https://cdn.sender.example/a.png\" alt=\"A\" width=\"20\" height=\"20\">";

fn person(user: i64) -> Invocation {
    Invocation {
        scope: "system".to_owned(),
        generation: 1,
        tenant: "default".to_owned(),
        plugin: "inbox".to_owned(),
        digest: "0".repeat(64),
        principal: Principal::User(user),
    }
}

async fn delivered(world: &World, user: i64, role: Role) -> String {
    let mailbox = world.cloud.mail.mailbox_by_role(user, role).await.unwrap();
    let stored = world
        .cloud
        .mail
        .append(
            user,
            mailbox.id,
            Bytes::from(NEWS),
            AppendOptions::default(),
        )
        .await
        .unwrap();
    stored.message_id.to_string()
}

#[sqlx::test(migrations = "./migrations")]
async fn pictures_from_the_web_stay_off_until_the_person_allows_them(db: PgPool) {
    let world = support::world(db);
    let ada = support::user(&world, "ada").await;
    let bob = support::user(&world, "bob").await;
    let mail = Capabilities::new(world.db.clone())
        .with_blobs(world.cloud.blobs.clone())
        .with_mail(world.cloud.mail.clone());
    let first = delivered(&world, ada, Role::Inbox).await;
    let second = delivered(&world, ada, Role::Inbox).await;
    let junk = delivered(&world, ada, Role::Junk).await;
    let shown = async |id: &str| mail.mail_view(&person(ada), id, BASE).await.unwrap();

    let held = shown(&first).await;
    assert!(!held.shows_pictures && !held.display.blocks.contains("pictures/0"));
    assert_eq!(held.display.remote.len(), 1);
    assert_eq!(
        mail.mail_remote_picture(&person(ada), &first, 0).await,
        Err(CapabilityError::Denied)
    );

    mail.allow_mail_pictures(&person(ada), &first, false)
        .await
        .unwrap();
    assert!(
        shown(&first)
            .await
            .display
            .blocks
            .contains("/plugin-mail/inbox/1/pictures/0")
    );
    assert!(!shown(&second).await.shows_pictures);
    assert_eq!(
        mail.mail_remote_picture(&person(ada), &first, 0)
            .await
            .unwrap(),
        "https://cdn.sender.example/a.png"
    );
    assert_eq!(
        mail.mail_remote_picture(&person(ada), &first, 1).await,
        Err(CapabilityError::NotFound)
    );

    mail.allow_mail_pictures(&person(ada), &second, true)
        .await
        .unwrap();
    assert!(shown(&second).await.shows_pictures);
    assert!(
        !shown(&junk).await.shows_pictures,
        "junk stays without pictures"
    );

    for attempt in [
        mail.mail_view(&person(bob), &first, BASE).await.err(),
        mail.allow_mail_pictures(&person(bob), &first, false)
            .await
            .err(),
        mail.mail_remote_picture(&person(bob), &first, 0)
            .await
            .err(),
    ] {
        assert_eq!(attempt, Some(CapabilityError::NotFound));
    }
}
