use std::collections::BTreeSet;
use std::io::Cursor;

use acloud_core::Cloud;
use acloud_core::testing::{many_files, many_files_at};
use anyhow::Context;
use app::support::data_export;
use futures_util::TryStreamExt;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use crate::client::Request;
use crate::running::{HOST, PASSWORD, Running};
use crate::s3_memory::{MOST_EXTRA_KB, read_all, resident_kb};
use crate::support;

const FILES: i32 = 200_000;
const OWNER: i64 = 1;

async fn ask(server: &Running) -> anyhow::Result<TcpStream> {
    let cookies: Vec<String> = server
        .cookies
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    let head = format!(
        "GET /account/export.zip HTTP/1.1\r\nHost: {HOST}\r\nConnection: close\r\nCookie: {}\r\n\r\n",
        cookies.join("; ")
    );
    let mut stream = TcpStream::connect(("127.0.0.1", server.port)).await?;
    stream.write_all(head.as_bytes()).await?;
    Ok(stream)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_list_of_a_great_many_files_is_not_held_in_memory() -> anyhow::Result<()> {
    let mut server = Running::start().await;
    let setup = Request::post("/setup")
        .json(&json!({"username": "root", "displayName": "Root", "password": PASSWORD}));
    assert_eq!(server.send(setup).await.0, 302);
    read_all(&server, ask(&server).await?).await?;
    let address = server
        .environment
        .iter()
        .find(|(name, _)| *name == "DATABASE_URL");
    let (_, address) = address.context("no database")?;
    many_files_at(address, OWNER, FILES).await?;
    let calm = resident_kb(&server)?;

    let started = std::time::Instant::now();
    let (head, total, peak) = read_all(&server, ask(&server).await?).await?;
    eprintln!("EXPORT {:?}", started.elapsed());

    assert_eq!(head, "HTTP/1.1 200");
    assert!(total > 1024 * 1024, "{total} bytes");
    let extra = peak.saturating_sub(calm);
    assert!(extra < MOST_EXTRA_KB, "{calm} KB calm, {extra} KB more");
    Ok(())
}

async fn exported(cloud: &Cloud, person: i64) -> anyhow::Result<(Value, Vec<Value>)> {
    let parts = data_export::stream(cloud, person, &json!({"username": "mia"})).await?;
    let bytes = parts.try_collect::<Vec<_>>().await?.concat();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let profile = serde_json::from_reader(zip.by_name("profile.json")?)?;
    let files = serde_json::from_reader(zip.by_name("files.json")?)?;
    Ok((profile, files))
}

#[laravel::test(app = support::app)]
async fn an_export_names_every_file_once_and_only_those_of_its_person(app: Application) {
    let mia = support::member(&app, "mia", false).await.user.id;
    let ben = support::member(&app, "ben", false).await.user.id;
    let cloud = app.resolve::<Cloud>().await;
    let (_, before) = exported(&cloud, mia).await.expect("an export");
    many_files(&cloud.db, mia, 2_345).await.expect("files");
    many_files(&cloud.db, ben, 3).await.expect("files");

    let (profile, files) = exported(&cloud, mia).await.expect("an export");

    assert!(before.is_empty(), "{before:?}");
    assert_eq!(profile["username"], "mia");
    let names: BTreeSet<_> = files.iter().map(|file| file["name"].as_str()).collect();
    assert_eq!((files.len(), names.len()), (2_345, 2_345));
    assert_eq!(
        (&files[0]["isFolder"], &files[0]["size"]),
        (&json!(false), &json!(1))
    );
}
