use acloud_apps::{AssetVariant, Bundle, ComponentPage, StoredAsset};
use acloud_core::testing::aging::age_dead_blobs;
use acloud_core::testing::assets::keep_assets;
use acloud_core::testing::releases::{TestResult, World, spec, world};
use acloud_engine::{Compressed, compressed};
use bytes::Bytes;
use serde_json::json;
use sqlx::PgPool;

const WASM: &str = "application/wasm";

fn engine() -> Vec<u8> {
    b"the same engine in every version ".repeat(400)
}

fn noise() -> Vec<u8> {
    let mut noise = vec![0; 8000];
    blake3::Hasher::new().finalize_xof().fill(&mut noise);
    noise
}

fn asset(path: &str, content: &[u8]) -> StoredAsset {
    StoredAsset {
        variant: AssetVariant::Sealed,
        path: path.to_owned(),
        media_type: WASM.to_owned(),
        blob_hash: blake3::hash(content).to_hex().to_string(),
        size: 0,
        br: None,
    }
}

async fn packed(world: &World, files: &[(&str, Vec<u8>)]) -> TestResult<Compressed> {
    let page = ComponentPage {
        manifest: json!({}),
        bundle: Bundle::default(),
        bundle_digest: String::new(),
        assets_digest: None,
        assets: files
            .iter()
            .map(|(path, bytes)| asset(path, bytes))
            .collect(),
    };
    let contents = files.iter().map(|(_, bytes)| Bytes::from(bytes.clone()));
    Ok(compressed(&world.cloud, page, contents.collect()).await?)
}

async fn sent(world: &World, plain: &[u8]) -> TestResult<Bundle> {
    let page = ComponentPage {
        manifest: json!({}),
        bundle: Bundle {
            plain: plain.to_vec(),
            ..Bundle::default()
        },
        bundle_digest: String::new(),
        assets_digest: None,
        assets: Vec::new(),
    };
    Ok(compressed(&world.cloud, page, Vec::new())
        .await?
        .page
        .bundle)
}

async fn kept(
    world: &World,
    (app, version): (&'static str, &'static str),
    files: &[(&str, Vec<u8>)],
) -> TestResult<Compressed> {
    let packed = packed(world, files).await?;
    for bytes in &packed.files {
        world.store(bytes.to_vec()).await?;
    }
    let staged = world.stage(spec(app).version(version)).await?;
    keep_assets(&world.db, &staged, &packed.page.assets).await?;
    Ok(packed)
}

fn encoding(packed: &Compressed) -> TestResult<String> {
    let br = packed.page.assets[0].br.as_ref();
    Ok(br.ok_or("nothing is compressed")?.0.clone())
}

async fn make_old(world: &World, blob: &str) -> TestResult {
    age_dead_blobs(&world.db).await?;
    let place = world.cloud.blobs.local(blob).await?;
    let file = std::fs::File::options().write(true).open(place)?;
    Ok(file.set_modified(std::time::UNIX_EPOCH)?)
}

async fn remove(world: &World, app: &str) -> TestResult {
    world.turn(app, false).await?;
    Ok(world.uninstall(app).await?)
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_file_is_compressed_once_for_all_versions_and_all_apps(db: PgPool) -> TestResult {
    let world = world(db)?;
    let words = |edition: &str| edition.repeat(3000).into_bytes();
    let files = |edition| {
        [
            ("engine.wasm", engine()),
            ("noise.wasm", noise()),
            ("words.wasm", words(edition)),
        ]
    };

    let first = kept(&world, ("app", "1.0.0"), &files("first")).await?;
    let second = kept(&world, ("app", "2.0.0"), &files("second")).await?;
    let third = kept(&world, ("app", "3.0.0"), &files("second")).await?;
    let other = kept(&world, ("other", "1.0.0"), &files("first")).await?;

    let counts = [&first, &second, &third, &other].map(|packed| packed.new);
    assert_eq!(counts, [3, 1, 0, 0]);
    assert_eq!(third.page.assets, second.page.assets);
    assert_eq!(other.page.assets, first.page.assets);
    assert_eq!(first.page.assets[1].br, None);
    assert_eq!(third.files.len(), 3);
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_compressed_file_that_got_lost_is_made_again(db: PgPool) -> TestResult {
    let world = world(db)?;
    let files = [("engine.wasm", engine())];
    let first = kept(&world, ("app", "1.0.0"), &files).await?;
    let lost = world.cloud.blobs.local(&encoding(&first)?).await?;
    std::fs::remove_file(&*lost)?;

    let second = kept(&world, ("app", "2.0.0"), &files).await?;

    assert_eq!(second.new, 1);
    assert_eq!(second.page.assets, first.page.assets);
    assert!(world.cloud.blobs.local(&encoding(&second)?).await.is_ok());
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn what_an_install_counts_on_stays_and_leaves_with_its_last_version(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let files = [("engine.wasm", engine())];
    let first = kept(&world, ("app", "1.0.0"), &files).await?;
    let blob = encoding(&first)?;
    make_old(&world, &blob).await?;

    let again = packed(&world, &files).await?;
    remove(&world, "app").await?;
    world.cloud.blobs.sweep().await?;

    assert_eq!(encoding(&again)?, blob);
    assert!(world.cloud.blobs.local(&blob).await.is_ok());
    make_old(&world, &blob).await?;
    world.cloud.blobs.sweep().await?;
    assert!(world.cloud.blobs.local(&blob).await.is_err());
    Ok(())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_page_of_an_app_is_compressed_before_anybody_asks_for_it(db: PgPool) -> TestResult {
    let world = world(db)?;
    let script = "export const page = () => 'a page';\n".repeat(200);

    let page = sent(&world, script.as_bytes()).await?;
    let small = sent(&world, b"export {}").await?;
    let dense = sent(&world, &noise()).await?;

    assert_eq!(page.plain, script.as_bytes());
    for smaller in [&page.brotli, &page.gzip] {
        assert!(
            smaller
                .as_ref()
                .is_some_and(|it| it.len() < script.len() / 2)
        );
    }
    for (as_it_is, plain) in [(small, b"export {}".to_vec()), (dense, noise())] {
        let expected = Bundle {
            plain,
            ..Bundle::default()
        };
        assert_eq!(as_it_is, expected);
    }
    Ok(())
}
