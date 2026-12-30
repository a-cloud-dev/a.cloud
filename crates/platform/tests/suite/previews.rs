use acloud_files::previews::{Size, show};
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use acloud_files::previews::Previews;
use acloud_platform::testing::outside::without_painter;
use acloud_platform::{CallBlobs, FileGrant, Giving, Host, Outside, PreviewPainter};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};
use tokio::sync::Semaphore;

use crate::drive::{MAIN, by, file, give, own_file, root};
use crate::harness::{Env, NOTES, OTHER, SCOPE, TestVault};
use crate::reading_feed::allow;

struct Unchanged;

impl PreviewPainter for Unchanged {
    fn small<'a>(
        &'a self,
        picture: &'a Path,
        _: &'a str,
        _: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>> {
        Box::pin(async move {
            let bytes = std::fs::read(picture).ok()?;
            bytes
                .starts_with(b"the file")
                .then(|| b"drawn small".to_vec())
        })
    }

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

#[tokio::test(flavor = "multi_thread")]
async fn an_app_gets_the_small_picture_of_a_picture_it_may_read() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let photo = file(&env, env.ada, home, "photo.png", "the file of a photo").await;
    let letter = file(&env, env.ada, home, "letter.pdf", "the file of a letter").await;
    let outside = Outside {
        painter: Arc::new(Unchanged),
        ..without_painter(Arc::new(TestVault))
    };
    let drive = Host::new(&env.cloud, outside).drive;
    let ada = acting(&env, Principal::User(env.ada));
    let job = Invocation {
        is_unattended: true,
        ..acting(&env, Principal::Service("job".into()))
    };
    let (named, photo, letter) = (env.ada.to_string(), photo.to_string(), letter.to_string());

    let early = drive.picture(&job, Some(&named), &photo).await;
    assert!(matches!(early, Err(CapabilityError::NotFound)));
    allow(&env, env.ada, false).await;

    let drawn = drive.picture(&job, Some(&named), &photo).await.unwrap();
    assert_eq!(drawn, b"drawn small");
    assert_eq!(drive.picture(&ada, None, &photo).await.unwrap(), drawn);
    let other = drive.picture(&ada, None, &letter).await;
    assert!(matches!(other, Err(CapabilityError::Invalid(_))));
    let agent = Invocation {
        agent_key: Some(1),
        ..ada
    };
    let asked = drive.picture(&agent, None, &photo).await;
    assert!(matches!(asked, Err(CapabilityError::NotFound)));
}

const PAINTING: Duration = Duration::from_millis(400);

struct Slow(Semaphore);

impl PreviewPainter for Slow {
    fn small<'a>(
        &'a self,
        _: &'a Path,
        _: &'a str,
        _: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>> {
        Box::pin(async move {
            let _permit = self.0.acquire().await.ok()?;
            tokio::time::sleep(PAINTING).await;
            Some(b"drawn small".to_vec())
        })
    }

    fn paint<'a>(
        &'a self,
        _: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Option<Previews>> + Send + 'a>> {
        Box::pin(async { None })
    }
}

fn painting(env: &Env, painter: Arc<dyn PreviewPainter>) -> Host {
    let outside = Outside {
        painter,
        ..without_painter(Arc::new(TestVault))
    };
    Host::new(&env.cloud, outside)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_that_asks_for_many_pictures_leaves_room_for_another() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let drive = painting(&env, Arc::new(Slow(Semaphore::new(2)))).drive;
    allow(&env, env.ada, false).await;
    let theirs = file(&env, env.ada, home, "theirs.png", "the file of theirs").await;
    let giving = Giving {
        plugin: OTHER,
        ..by(env.ada)
    };
    let wanted = FileGrant {
        node: theirs,
        can_write: false,
    };
    env.capabilities
        .gifts
        .give_chosen(giving, wanted)
        .await
        .unwrap();
    let mut flood = tokio::task::JoinSet::new();
    for number in 0..20 {
        let name = format!("{number}.png");
        let photo = file(&env, env.ada, home, &name, &format!("the file {number}")).await;
        let (drive, ada) = (drive.clone(), acting(&env, Principal::User(env.ada)));
        flood.spawn(async move { drive.picture(&ada, None, &photo.to_string()).await });
    }
    tokio::time::sleep(PAINTING / 2).await;
    let other = Invocation {
        plugin: OTHER.into(),
        ..acting(&env, Principal::User(env.ada))
    };

    let asked = Instant::now();
    drive
        .picture(&other, None, &theirs.to_string())
        .await
        .unwrap();

    assert!(asked.elapsed() < PAINTING * 3, "{:?}", asked.elapsed());
    for drawn in flood.join_all().await {
        drawn.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_too_large_to_draw_is_no_picture() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let drive = painting(&env, Arc::new(Unchanged)).drive;
    allow(&env, env.ada, false).await;
    let huge = format!("the file{}", "x".repeat(50 << 20));
    let photo = file(&env, env.ada, home, "huge.png", &huge).await;
    let ada = acting(&env, Principal::User(env.ada));

    let asked = drive.picture(&ada, None, &photo.to_string()).await;

    assert!(
        matches!(asked, Err(CapabilityError::Invalid(_))),
        "{asked:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_small_picture_crosses_into_the_app_as_bytes() {
    let env = Env::painted(Arc::new(Unchanged)).await;
    let home = root(&env, env.ada).await;
    let node = file(&env, env.ada, home, "a.png", "the file").await;
    allow(&env, env.ada, false).await;

    let answer = env
        .as_user(env.ada, &["file-picture", &node.to_string()])
        .await;

    assert_eq!(answer, "ok:drawn small");
}
