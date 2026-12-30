use acloud_files::previews::{Size, show};
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

use acloud_files::previews::Previews;
use acloud_platform::testing::outside::without_painter;
use acloud_platform::{CallBlobs, Host, Outside, PreviewPainter};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};

use crate::drive::{MAIN, give, own_file};
use crate::harness::{Env, NOTES, SCOPE, TestVault};

struct Unchanged;

impl PreviewPainter for Unchanged {
    fn paint<'a>(
        &'a self,
        picture: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Option<Previews>> + Send + 'a>> {
        Box::pin(async move {
            let bytes = std::fs::read(picture).ok()?;
            bytes.starts_with(b"picture").then(|| Previews {
                small: bytes.clone(),
                large: bytes,
            })
        })
    }
}

fn acting(env: &Env, principal: Principal) -> Invocation {
    Invocation {
        scope: SCOPE.into(),
        generation: env.generation,
        tenant: MAIN.into(),
        plugin: NOTES.into(),
        digest: blake3::hash(crate::guest::guest()).to_hex().to_string(),
        principal,
        agent_key: None,
        is_unattended: false,
    }
}

async fn upload(capabilities: &Host, invocation: &Invocation, bytes: &[u8]) -> (String, CallBlobs) {
    let mut call = CallBlobs::default();
    let mut upload = capabilities.blobs.start("p.png", "image/png").unwrap();
    upload.write(bytes).await.unwrap();
    let blob = capabilities
        .blobs
        .finish(invocation, upload, &mut call)
        .await
        .unwrap();
    (blob.id, call)
}

async fn version(env: &Env, node: i64) -> String {
    env.cloud
        .files()
        .find(env.ada, node)
        .await
        .unwrap()
        .node
        .etag
}

async fn set(
    env: &Env,
    person: Principal,
    node: i64,
    bytes: &[u8],
    version: &str,
) -> Result<(), CapabilityError> {
    let capabilities = Host::new(
        &env.cloud,
        Outside {
            painter: Arc::new(Unchanged),
            ..without_painter(Arc::new(TestVault))
        },
    );
    let invocation = acting(env, person.clone());
    let uploader = match person {
        Principal::User(_) => invocation.clone(),
        Principal::Service(_) => acting(env, Principal::User(env.ada)),
    };
    let (picture, call) = upload(&capabilities, &uploader, bytes).await;
    capabilities
        .drive
        .set_preview(&invocation, &node.to_string(), (&picture, version), &call)
        .await
}

async fn shown(env: &Env, node: i64) -> Option<Vec<u8>> {
    let version = version(env, node).await;
    let mut c = env.cloud.base.connection().await.unwrap();
    show(&mut c, node, &version, Size::Small).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn only_an_app_that_may_change_the_file_gives_it_a_picture() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "letter.docx").await;
    let now = version(&env, node).await;
    let ada = Principal::User(env.ada);

    let ungiven = set(&env, ada.clone(), node, b"picture", &now).await;
    assert!(matches!(ungiven, Err(CapabilityError::NotFound)));
    give(&env, env.ada, node, false).await.unwrap();
    let reading = set(&env, ada.clone(), node, b"picture", &now).await;
    assert!(matches!(reading, Err(CapabilityError::Denied)));
    give(&env, env.ada, node, true).await.unwrap();
    let other = set(&env, Principal::User(env.bob), node, b"picture", &now).await;
    assert!(matches!(other, Err(CapabilityError::NotFound)));
    let job = Principal::Service("job".into());
    let background = set(&env, job, node, b"picture", &now).await;
    assert!(background.is_err());
    assert_eq!(shown(&env, node).await, None);

    set(&env, ada, node, b"picture of page one", &now)
        .await
        .unwrap();
    let expected = b"picture of page one".to_vec();
    assert_eq!(shown(&env, node).await, Some(expected));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stale_version_a_large_file_and_other_bytes_are_refused() {
    let env = Env::new().await;
    let node = own_file(&env, env.ada, "letter.docx").await;
    give(&env, env.ada, node, true).await.unwrap();
    let now = version(&env, node).await;
    let ada = Principal::User(env.ada);
    let mut heavy = b"picture".to_vec();
    heavy.resize((1 << 20) + 1, 0);

    let stale = set(&env, ada.clone(), node, b"picture", "older").await;
    assert!(matches!(stale, Err(CapabilityError::Conflict(_))));
    let large = set(&env, ada.clone(), node, &heavy, &now).await;
    assert!(matches!(large, Err(CapabilityError::Limit(_))));
    let other = set(&env, ada, node, b"<svg/>", &now).await;
    assert!(matches!(other, Err(CapabilityError::Invalid(_))));
    assert_eq!(shown(&env, node).await, None);
}
