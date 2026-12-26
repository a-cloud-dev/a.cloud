use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, ensure};
use serde_json::Value;

use crate::client::Request;
use crate::running::{Running, command};
use crate::s3_copies::files_in;
use crate::s3_memory::{SMALL, started_with};
use acloud_s3::testing::{Bucket, Flaw};

const FILES: &str = "/remote.php/dav/files/root";

struct World {
    bucket: Bucket,
    server: Running,
    login: String,
    folder: tempfile::TempDir,
}

impl World {
    async fn new() -> anyhow::Result<Self> {
        let bucket = Bucket::new(0, Flaw::Nothing);
        let folder = tempfile::tempdir()?;
        let own = [
            ("APP_KEY", format!("base64:{}=", "A".repeat(43))),
            ("DATA_DIR", text_of(&folder.path().join("one"))),
        ];
        let (server, login) = started_with(&bucket, &own).await?;
        Ok(Self {
            bucket,
            server,
            login,
            folder,
        })
    }

    fn data(&self) -> PathBuf {
        self.folder.path().join("one")
    }

    async fn put(&self, name: &str, body: Vec<u8>) -> anyhow::Result<i64> {
        let put = Request::new("PUT", &format!("{FILES}/{name}"));
        let head = sent(&self.server, &self.login, put, body, 201).await?;
        let id = head
            .lines()
            .find_map(|line| line.strip_prefix("oc-fileid: "))
            .context("no file id")?;
        Ok(id.chars().take(8).collect::<String>().parse()?)
    }
}

fn text_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

async fn sent(
    server: &Running,
    login: &str,
    mut request: Request,
    body: Vec<u8>,
    expected: u16,
) -> anyhow::Result<String> {
    request.body = body;
    let line = format!("{} {}", request.method, request.path);
    let reply = server
        .exchange(request.header("authorization", login))
        .await?;
    ensure!(reply.status == expected, "{line}: {}", reply.status);
    Ok(reply.head)
}

fn document(words: &str) -> anyhow::Result<Vec<u8>> {
    let mut package = zip::ZipWriter::new(Cursor::new(Vec::new()));
    package.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )?;
    let text = format!(
        "<w:document xmlns:w=\"w\"><w:body><w:p><w:r><w:t>{words}</w:t></w:r></w:p></w:body></w:document>"
    );
    package.write_all(text.as_bytes())?;
    Ok(package.finish()?.into_inner())
}

fn picture() -> anyhow::Result<Vec<u8>> {
    let mut png = Vec::new();
    let picture = image::RgbImage::from_pixel(600, 300, image::Rgb([200, 30, 30]));
    image::DynamicImage::ImageRgb8(picture)
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)?;
    Ok(png)
}

fn on_disk(folder: &Path) -> anyhow::Result<u64> {
    Ok(files_in(folder)?.iter().map(|(_, size)| size).sum())
}

async fn found(server: &mut Running, word: &str) -> anyhow::Result<Vec<String>> {
    for _ in 0..60 {
        let path = format!("/search/full?q={word}&longer=true");
        let (_, body) = server
            .send(Request::get(&path).header("accept", "application/json"))
            .await;
        let answer: Value = serde_json::from_str(&body)?;
        let hits = answer["groups"][0]["hits"].as_array();
        let titles: Vec<String> = hits
            .into_iter()
            .flatten()
            .filter_map(|hit| hit["title"].as_str().map(str::to_owned))
            .collect();
        if !titles.is_empty() {
            return Ok(titles);
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Ok(Vec::new())
}

#[tokio::test(flavor = "multi_thread")]
async fn search_previews_and_zip_read_files_that_lie_only_in_s3() -> anyhow::Result<()> {
    let mut world = World::new().await?;
    let words = b"the zebrafinch sings".to_vec();
    let notes = world.put("notes.txt", words).await?;
    let offer = world
        .put("offer.docx", document("a quokka smiles")?)
        .await?;
    let photo = world.put("photo.png", picture()?).await?;
    assert_eq!(world.bucket.sizes().len(), 3);

    assert_eq!(found(&mut world.server, "zebrafinch").await?, ["notes.txt"]);
    assert_eq!(found(&mut world.server, "quokka").await?, ["offer.docx"]);
    let thumbnail = Request::get(&format!("/files/{photo}/thumbnail?size=256"));
    assert_eq!(world.server.send(thumbnail).await.0, 200);
    let archive = Request::get(&format!("/files/archive?ids={notes},{offer},{photo}"));
    let zip = world.server.send_reply(archive).await.bytes;
    let mut zip = zip::ZipArchive::new(Cursor::new(zip))?;
    let mut notes = String::new();
    zip.by_name("notes.txt")?.read_to_string(&mut notes)?;
    assert_eq!((zip.len(), notes.as_str()), (3, "the zebrafinch sings"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_of_files_in_s3_is_whole_and_leaves_no_copy_behind() -> anyhow::Result<()> {
    let world = World::new().await?;
    let content: Vec<u8> = (0_u32..).flat_map(u32::to_le_bytes).take(SMALL).collect();
    world.put("numbers.bin", content.clone()).await?;
    let backup = world.folder.path().join("backup");

    let mut create = command(&world.server.environment);
    let made = create.args(["backup:create", &text_of(&backup)]).status()?;

    assert!(made.success());
    assert_eq!(on_disk(&world.data().join("copies"))?, 0);
    let elsewhere = Bucket::new(0, Flaw::Nothing);
    let base = std::env::var("DATABASE_URL")?;
    let other = [
        (
            "DATABASE_URL",
            acloud_core::testing::empty_database(&base).await?,
        ),
        ("DATA_DIR", text_of(&world.folder.path().join("restored"))),
        ("S3_ENDPOINT", elsewhere.serve().await?),
    ];
    let target = [world.server.environment.as_slice(), &other].concat();
    let mut restore = command(&target);
    let restored = restore
        .args(["backup:restore", &text_of(&backup)])
        .status()?;
    assert!(restored.success());
    let second = world.server.beside_with(&other).await;
    let get = Request::get(&format!("{FILES}/numbers.bin"));
    let read = second.exchange(get.header("authorization", &world.login));
    assert!(read.await?.bytes == content);
    assert_eq!(elsewhere.sizes(), [SMALL]);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_index_reads_only_the_beginning_of_a_long_text() -> anyhow::Result<()> {
    let mut world = World::new().await?;
    let mut long = b"a numbat hides ".to_vec();
    long.resize(8 * SMALL, b'\n');
    world.put("long.txt", long).await?;

    assert_eq!(found(&mut world.server, "numbat").await?, ["long.txt"]);

    assert_eq!(on_disk(&world.data().join("copies"))?, 0);
    Ok(())
}
