use acloud_files::Permissions;
use acloud_platform::{FileGrant, Giving, Uploader};
use acloud_rights::Error as CapabilityError;

use crate::drive::{MAIN, by, folder, give, own_file, root, share};
use crate::drive_zones::close_files_outside_the_vpn;
use crate::harness::{Env, NOTES, OTHER};
use crate::uploads::request;

const COPIES: &str = "SELECT count(*) FROM plugin_blobs b JOIN nodes n ON n.blob = b.blob
    WHERE n.id = $1 AND b.id = $2 AND NOT b.is_borrowed AND NOT b.is_kept";

fn uploader(person: i64) -> Uploader<'static> {
    Uploader {
        tenant: MAIN,
        plugin: NOTES,
        user: person,
    }
}

fn other(person: i64) -> Giving<'static> {
    Giving {
        plugin: OTHER,
        ..by(person)
    }
}

async fn copied(env: &Env, person: i64, node: i64) -> Result<String, CapabilityError> {
    let gifts = &env.capabilities.gifts;
    let entry = gifts.handed_on(person, None, "vpn", node).await?;
    let copy = env.capabilities.uploads.copy_of(uploader(person), &entry);
    Ok(copy.await?.id)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_shares_the_stored_bytes_and_outlives_the_file() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "offer.pdf").await;

    let copy = copied(&env, env.ada, node).await.unwrap();

    let shared: i64 = sqlx::query_scalar(COPIES)
        .bind(node)
        .bind(&copy)
        .fetch_one(&env.cloud.db)
        .await
        .unwrap();
    assert_eq!(shared, 1);
    let kept = request(&env, &copy, &[&["keep", &copy], &["read", &copy, "0", "7"]]).await;
    assert!(kept.iter().all(|line| line.starts_with("ok")), "{kept:?}");
    let given = env.capabilities.gifts.given_by(MAIN, env.ada).await;
    assert_eq!(given.unwrap(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn copies_wait_within_the_limits_of_uploads() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "offer.pdf").await;
    for _ in 0..40 {
        copied(&env, env.ada, node).await.unwrap();
    }

    let one_more = copied(&env, env.ada, node).await;

    assert!(matches!(one_more, Err(CapabilityError::Limit(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_file_the_person_may_read_is_handed_on() {
    let env = Env::new().await;
    let theirs = own_file(&env, env.ada, "offer.pdf").await;
    let home = root(&env, env.bob).await;
    let inside = folder(&env, env.bob, home, "Letters").await;

    for node in [theirs, inside, home, 999_999] {
        let handed = copied(&env, env.bob, node).await;
        assert!(matches!(handed, Err(CapabilityError::NotFound)), "{node}");
    }
    share(&env, theirs, Permissions::READ).await;

    assert!(copied(&env, env.bob, theirs).await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_hands_on_only_what_it_was_given_itself() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "offer.pdf").await;
    let gifts = &env.capabilities.gifts;
    let from = |giving| gifts.handed_on(env.ada, Some(giving), "vpn", node);

    let before = from(by(env.ada)).await;
    give(&env, env.ada, node, false).await.unwrap();

    assert!(matches!(before, Err(CapabilityError::NotFound)));
    assert!(from(by(env.ada)).await.is_ok());
    assert!(from(other(env.ada)).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_handed_on_where_files_are_closed() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "offer.pdf").await;
    close_files_outside_the_vpn(&env).await;
    let gifts = &env.capabilities.gifts;

    let outside = gifts.handed_on(env.ada, None, "public", node).await;
    let inside = gifts.handed_on(env.ada, None, "vpn", node).await;

    assert!(matches!(outside, Err(CapabilityError::Denied)));
    assert!(inside.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_file_is_an_ordinary_grant_to_read() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "offer.pdf").await;

    let given = give(&env, env.ada, node, false).await;

    let wanted = FileGrant {
        node,
        can_write: false,
    };
    assert_eq!(given, Some(wanted));
    let listed = env.capabilities.gifts.given_by(MAIN, env.ada).await;
    assert_eq!(listed.unwrap().len(), 1);
}
