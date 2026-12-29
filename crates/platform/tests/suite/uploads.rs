use std::time::Duration;

use acloud_platform::Uploader;
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};

use crate::drive::{MAIN, by, give, own_file};
use crate::harness::{Env, NOTES};

fn uploader(env: &Env) -> Uploader<'static> {
    Uploader {
        tenant: MAIN,
        plugin: NOTES,
        user: env.ada,
    }
}

pub async fn surface_upload(env: &Env, text: &str) -> CapabilityResult<String> {
    let mut upload = env
        .capabilities
        .blobs
        .start("page.pdf", "application/pdf")?;
    upload.write(text.as_bytes()).await?;
    let stored = env
        .capabilities
        .uploads
        .accept(uploader(env), upload)
        .await?;
    Ok(stored.id)
}

pub async fn request(env: &Env, id: &str, steps: &[&[&str]]) -> Vec<String> {
    let remember: &[&str] = &["remember", id];
    let steps: Vec<&[&str]> = std::iter::once(remember)
        .chain(steps.iter().copied())
        .collect();
    let mut call = env.invocation(NOTES, env.ada, MAIN, &steps);
    call.files = vec![id.to_owned()];
    let mut lines = env.call(call, Duration::from_secs(20)).await.unwrap();
    lines.split_off(1)
}

async fn waits(env: &Env, id: &str) -> bool {
    let ids = [id.to_owned()];
    let found = env.capabilities.uploads.unclaimed(uploader(env), &ids);
    found.await.is_ok()
}

async fn writable_file(env: &Env) -> (i64, String) {
    let node = own_file(env, env.ada, "a.pdf").await;
    give(env, env.ada, node, true).await.unwrap();
    (node, node.to_string())
}

async fn version(env: &Env, node: i64) -> String {
    let found = env.cloud.files().find(env.ada, node).await.unwrap();
    found.node.etag
}

const MAY_WAIT: usize = 40;

#[tokio::test(flavor = "multi_thread")]
async fn parallel_uploads_cannot_pass_the_number_that_may_wait() {
    let env = Env::new().await;
    for number in 0..MAY_WAIT - 2 {
        surface_upload(&env, &number.to_string()).await.unwrap();
    }

    let (a, b, c, d) = tokio::join!(
        surface_upload(&env, "a"),
        surface_upload(&env, "b"),
        surface_upload(&env, "c"),
        surface_upload(&env, "d"),
    );

    let taken = [a, b, c, d].iter().filter(|one| one.is_ok()).count();
    assert_eq!(taken, 2);
    let waiting = env.capabilities.uploads.waiting(uploader(&env)).await;
    assert_eq!(waiting.unwrap(), i64::try_from(MAY_WAIT).unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn uploads_that_are_still_arriving_count_too() {
    let env = Env::new().await;
    let mut arriving = Vec::new();
    for _ in 0..MAY_WAIT {
        let started = env
            .capabilities
            .uploads
            .start(uploader(&env), "a.txt", "text/plain");
        arriving.push(started.await.unwrap());
    }
    let one_more = env
        .capabilities
        .uploads
        .start(uploader(&env), "b.txt", "text/plain")
        .await;
    assert!(matches!(one_more, Err(CapabilityError::Limit(_))));

    arriving.pop();

    let again = env
        .capabilities
        .uploads
        .start(uploader(&env), "b.txt", "text/plain")
        .await;
    assert!(again.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_goes_on_past_the_number_of_uploads_that_may_wait() {
    let env = Env::new().await;
    let (node, id) = writable_file(&env).await;

    for number in 0..60 {
        let upload = surface_upload(&env, &format!("page {number}")).await;
        let upload = upload.unwrap_or_else(|error| panic!("save {number}: {error}"));
        let current = version(&env, node).await;
        let lines = request(&env, &upload, &[&["file-autosave", &id, &current]]).await;
        assert!(lines[0].starts_with("ok:file:"), "{}", lines[0]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn uploads_nobody_uses_stay_limited() {
    let env = Env::new().await;
    for number in 0..40 {
        surface_upload(&env, &format!("page {number}"))
            .await
            .unwrap();
    }

    let one_more = surface_upload(&env, "one more").await;

    assert!(matches!(one_more, Err(CapabilityError::Limit(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_save_and_a_rolled_back_release_leave_the_upload() {
    let env = Env::new().await;
    let (node, id) = writable_file(&env).await;
    let upload = surface_upload(&env, "typed").await.unwrap();

    let refused = request(&env, &upload, &[&["file-replace", &id, "stale"]]).await;
    assert!(refused[0].starts_with("err:"), "{}", refused[0]);
    let release: &[&str] = &["release", &upload];
    request(&env, &upload, &[&["begin"], release, &["rollback"]]).await;

    assert!(waits(&env, &upload).await);
    let current = version(&env, node).await;
    let saved = request(&env, &upload, &[&["file-replace", &id, &current]]).await;
    assert!(saved[0].starts_with("ok:file:"), "{}", saved[0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_released_upload_is_gone_and_a_kept_one_stays() {
    let env = Env::new().await;
    let (node, id) = writable_file(&env).await;

    let released = surface_upload(&env, "not wanted").await.unwrap();
    request(&env, &released, &[&["release", &released]]).await;
    assert!(!waits(&env, &released).await);

    let kept = surface_upload(&env, "wanted").await.unwrap();
    let current = version(&env, node).await;
    let save: &[&str] = &["file-replace", &id, &current];
    let lines = request(&env, &kept, &[save, &["keep-last"]]).await;
    assert_eq!(lines[1], "ok:");
    assert_eq!(
        env.notes(&[&["read", &kept, "0", "6"]]).await,
        ["ok:wanted"]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn choosing_a_file_again_never_takes_writing_away_and_taking_back_does() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "a.txt").await;
    give(&env, env.ada, node, true).await.unwrap();

    let again = give(&env, env.ada, node, false).await.unwrap();

    assert!(again.can_write);
    env.capabilities
        .gifts
        .take_back(by(env.ada), node)
        .await
        .unwrap();
    let id = node.to_string();
    let after = env.notes(&[&["file-get", &id]]).await;
    assert_eq!(after, ["err:not-found:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_an_app_keeps_stays_when_the_account_that_uploaded_it_is_deleted() {
    let env = Env::new().await;
    let kept = surface_upload(&env, "shared").await.unwrap();
    let waiting = surface_upload(&env, "waiting").await.unwrap();
    let lines = request(&env, &kept, &[&["keep", &kept]]).await;
    assert_eq!(lines, ["ok:"]);

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(env.ada)
        .execute(&mut *env.cloud.connection().await.unwrap())
        .await
        .unwrap();

    let blobs = env.capabilities.blobs;
    let gone = blobs.not_kept(MAIN, NOTES, &[&kept, &waiting]).await;
    assert_eq!(gone.unwrap(), [waiting]);
}
