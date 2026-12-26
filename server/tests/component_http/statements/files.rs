use acloud_core::Cloud;
use acloud_core::testing::filing::Put;
use acloud_files::blobs::BlobStream;
use bytes::Bytes;
use laravel::testing::prelude::*;
use serde_json::json;

use super::{Counted, PLUGIN, bounds};

const FILES: usize = 1200;
const FOLDERS: usize = 150;

impl Counted {
    async fn choose(&self, node: i64) {
        let response = self
            .world
            .app
            .post(format!("/apps/{PLUGIN}/choices"))
            .acting_as(&self.world.member)
            .header("x-acloud-zone", "admin")
            .header("content-type", "application/json")
            .json(json!({ "node": node, "write": false }))
            .await;
        response.assert_status(204);
    }
}

async fn folder_of_many(counted: &Counted) -> i64 {
    let cloud = counted.world.app.resolve::<Cloud>().await;
    let person = counted.world.member.user.id;
    let root = cloud.files().root(person).await.expect("root").node.id;
    let made = cloud.files().create_dir(person, root, "many").await;
    let folder = made.expect("folder").node.id;
    for number in 0..FILES {
        let content = Ok::<_, std::io::Error>(Bytes::from_static(b"x"));
        let stream: BlobStream = Box::pin(futures_util::stream::iter([content]));
        let blob = cloud.blobs.store(stream, None, ()).await.expect("blob").0;
        let name = format!("{number:04}.txt");
        let written = cloud
            .files()
            .put(person, Put::new(folder, &name, blob))
            .await;
        written.expect("a file");
    }
    folder
}

#[tokio::test(flavor = "multi_thread")]
async fn listing_a_large_folder_stays_within_its_statements() {
    let counted = Counted::with_the_app().await;
    let folder = folder_of_many(&counted).await;
    let path = format!("/files/folders/{folder}");

    let web = counted.count(&path, &[], "0000.txt").await;
    counted.choose(folder).await;
    let path = format!("/apps/{PLUGIN}/folder/{folder}");
    let platform = counted.call(&path, "1200").await;

    web.within(&bounds(&[
        ("other", 7),
        ("person", 5),
        ("ping", 13),
        ("session", 1),
    ]));
    platform.within(&bounds(&[
        ("grants", 6),
        ("other", 6),
        ("person", 19),
        ("ping", 32),
        ("rules", 6),
        ("session", 1),
    ]));
}

#[tokio::test(flavor = "multi_thread")]
async fn listing_the_chosen_folders_stays_within_its_statements() {
    let counted = Counted::with_the_app().await;
    let cloud = counted.world.app.resolve::<Cloud>().await;
    let person = counted.world.member.user.id;
    let root = cloud.files().root(person).await.expect("root").node.id;
    for number in 0..FOLDERS {
        let name = format!("{number:04}");
        let made = cloud.files().create_dir(person, root, &name).await;
        counted.choose(made.expect("folder").node.id).await;
    }
    let path = format!("/apps/{PLUGIN}/given");

    let platform = counted.call(&path, "150").await;

    platform.within(&bounds(&[
        ("grants", 1),
        ("other", 7),
        ("person", 3),
        ("ping", 12),
        ("rules", 1),
        ("session", 1),
    ]));
}
