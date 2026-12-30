use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use acloud_core::testing::aging;
use acloud_core::{Cloud, CloudConfig};
use acloud_files::blobs::Remote;
use acloud_s3::testing::real::RealStore;
use acloud_s3::{S3BlobStore, S3Limits};
use anyhow::{Context, ensure};
use serde_json::{Value, json};

use crate::client::{Reply, Request};
use crate::running::{PASSWORD, Running, basic};
use crate::s3_copies::files_in;
use crate::s3_parts::patterned;

const APP_KEY: &str = "base64:QUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUE=";
const PART: usize = 5 * 1024 * 1024;
const LARGE: usize = 9 * PART + 4_321;
const CHUNK: usize = 2 * PART + 77;
const FILES: &str = "/remote.php/dav/files/root";
const UPLOADS: &str = "/remote.php/dav/uploads/root/holiday";
const TRASH: &str = "/remote.php/dav/trashbin/root/trash";

struct World {
    real: RealStore,
    server: Running,
    login: String,
}

impl World {
    async fn new() -> anyhow::Result<Self> {
        let real = RealStore::from_environment("server")?;
        let store = &real.config;
        let settings = [
            ("APP_KEY", APP_KEY.to_owned()),
            ("BLOB_BACKEND", "s3".to_owned()),
            ("S3_ALLOW_HTTP", "true".to_owned()),
            ("S3_ENDPOINT", store.endpoint.clone()),
            ("S3_BUCKET", store.bucket.clone()),
            ("S3_REGION", store.region.clone()),
            ("S3_PREFIX", store.prefix.clone()),
            ("S3_ACCESS_KEY", store.access_key.clone()),
            ("S3_SECRET_KEY", store.secret_key.clone()),
            ("S3_PART_BYTES", PART.to_string()),
        ];
        let mut server = Running::start_with(&settings).await;
        let setup = Request::post("/setup")
            .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
        ensure!(server.send(setup).await.0 == 302, "the setup was refused");
        let created = Request::post("/account/apps").json(&json!({"name": "real store"}));
        let created: Value = serde_json::from_str(&server.send(created).await.1)?;
        let secret = created["secret"].as_str().context("no secret")?;
        let login = basic("root", secret);
        Ok(Self {
            real,
            server,
            login,
        })
    }

    async fn asked(&self, mut request: Request, body: Vec<u8>) -> anyhow::Result<Reply> {
        request.body = body;
        let request = request.header("authorization", &self.login);
        Ok(self.server.exchange(request).await?)
    }

    async fn done(&self, method: &'static str, path: &str, body: &[u8]) -> anyhow::Result<()> {
        let reply = self
            .asked(Request::new(method, path), body.to_vec())
            .await?;
        ensure!(
            matches!(reply.status, 201 | 204),
            "{method} {path}: {}",
            reply.status
        );
        Ok(())
    }

    async fn assert_served(&self, name: &str, content: &[u8]) -> anyhow::Result<()> {
        let path = format!("{FILES}/{name}");
        let whole = self.asked(Request::get(&path), Vec::new()).await?;
        ensure!(whole.status == 200, "GET {path}: {}", whole.status);
        assert_eq!(blake3::hash(&whole.bytes), blake3::hash(content));
        let last = content.len() - 1;
        for (first, end) in [(0, 0), (PART - 3, PART + 3), (last, last), (0, last)] {
            let request = Request::get(&path).header("range", format!("bytes={first}-{end}"));
            let part = self.asked(request, Vec::new()).await?;
            ensure!(part.status == 206, "{first}-{end}: {}", part.status);
            assert!(part.bytes == content[first..=end], "{first}-{end}");
        }
        Ok(())
    }

    async fn forget_the_grace_time(&self) -> anyhow::Result<()> {
        let value = |name: &str| {
            let mut all = self.server.environment.iter().rev();
            let found = all.find(|(known, _)| *known == name);
            found.map(|(_, value)| value.clone()).context("not set")
        };
        let config = CloudConfig {
            database_url: value("DATABASE_URL")?,
            data: value("DATA_DIR")?.into(),
            max_connections: 2,
            app_key: APP_KEY.to_owned(),
        };
        let store = S3BlobStore::new(self.real.config.clone(), S3Limits::default())?;
        let remote = Remote {
            store: Arc::new(store),
            copy_bytes: 0,
            part_bytes: PART as u64,
            parts_at_once: Some(1),
        };
        let cloud = Cloud::open_with(&config, Some(remote), None).await?;
        aging::age_dead_blobs(&cloud.db).await?;
        aging::age_loose_pieces(&cloud.db).await?;
        Ok(())
    }

    async fn holds_only(&self, before: &[String]) -> anyhow::Result<bool> {
        for _ in 0..60 {
            self.forget_the_grace_time().await?;
            if self.real.objects().await? == before && self.real.unfinished().await? == 0 {
                return Ok(true);
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        Ok(false)
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a real S3 server, see docs/services.md"]
async fn large_files_live_in_a_real_store_and_leave_nothing_behind() -> anyhow::Result<()> {
    let world = World::new().await?;
    let before = world.real.objects().await?;
    let sent = patterned(LARGE);
    let chunked: Vec<u8> = sent.iter().map(|byte| byte.wrapping_add(1)).collect();

    world
        .done("PUT", &format!("{FILES}/sent.bin"), &sent)
        .await?;
    world.done("MKCOL", UPLOADS, &[]).await?;
    for (index, chunk) in chunked.chunks(CHUNK).enumerate() {
        let path = format!("{UPLOADS}/{:05}", index + 1);
        world.done("PUT", &path, chunk).await?;
    }
    let target = format!("https://{}{FILES}/chunked.bin", crate::running::HOST);
    let assemble = Request::new("MOVE", &format!("{UPLOADS}/.file")).header("destination", &target);
    assert_eq!(world.asked(assemble, Vec::new()).await?.status, 201);

    world.assert_served("sent.bin", &sent).await?;
    world.assert_served("chunked.bin", &chunked).await?;
    assert!(world.real.objects().await?.len() >= before.len() + 2);
    let data = world
        .server
        .environment
        .iter()
        .find(|(name, _)| *name == "DATA_DIR");
    let (_, data) = data.context("no DATA_DIR")?;
    let on_disk = files_in(Path::new(data))?;
    assert!(
        on_disk.iter().all(|(_, size)| *size < PART as u64),
        "{on_disk:?}"
    );

    for name in ["sent.bin", "chunked.bin"] {
        world
            .done("DELETE", &format!("{FILES}/{name}"), &[])
            .await?;
    }
    world.done("DELETE", TRASH, &[]).await?;
    assert!(
        world.holds_only(&before).await?,
        "{:?}",
        world.real.objects().await?
    );
    Ok(())
}
