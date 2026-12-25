use std::io::Cursor;
use std::path::{Path, PathBuf};

use acloud_plugins::sdk::build_signed_registry_index;
use acloud_plugins::sign_bytes;
use ed25519_dalek::SigningKey;
use image::{DynamicImage, Rgb, RgbImage};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{ICON, Release, release};

const ACCENTS: [[u8; 3]; 4] = [[26, 115, 232], [24, 128, 56], [227, 116, 0], [147, 52, 230]];
const DESCRIPTION: &str = "[descriptions]\nen = \"Keeps a lamp for every desk and shows who switched it on.\"\n\
    de = \"Verwaltet eine Lampe je Schreibtisch und zeigt, wer sie eingeschaltet hat.\"\n";

fn screen(accent: [u8; 3]) -> Vec<u8> {
    let picture = RgbImage::from_fn(1280, 800, |x, y| {
        let is_bar = y < 96;
        let is_side = x < 260;
        let is_row = x > 320 && x < 1200 && y > 160 && (y - 160) % 104 < 72;
        if is_bar {
            Rgb(accent)
        } else if is_side {
            Rgb([232, 234, 237])
        } else if is_row {
            Rgb([241, 243, 244])
        } else {
            Rgb([255, 255, 255])
        }
    });
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(picture)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("png");
    bytes.into_inner()
}

fn pictured(id: &'static str, pictures: usize) -> Release {
    const NAMES: [&str; 4] = [
        "assets/one.png",
        "assets/two.png",
        "assets/three.png",
        "assets/four.png",
    ];
    let shots = NAMES
        .into_iter()
        .zip(ACCENTS)
        .take(pictures)
        .map(|(name, accent)| (name, screen(accent)));
    Release {
        sections: DESCRIPTION,
        assets: std::iter::once(("assets/icon.svg", ICON.to_vec()))
            .chain(shots)
            .collect(),
        ..release(id, "1.0.0", Fixture::Tail)
    }
}

#[test]
#[ignore = "writes the registry that resources/e2e/store-gallery.spec.ts serves"]
fn writes_the_registry_of_the_gallery_browser_test() {
    write_registry(&[pictured("desk-lamps", 4), pictured("one-picture", 1)]);
}

pub(super) fn write_registry(releases: &[Release]) {
    let variable = |name: &str| std::env::var(name).expect("the browser test sets it");
    let directory = PathBuf::from(variable("ACLOUD_E2E_REGISTRY"));
    let packages: Vec<_> = releases
        .iter()
        .map(|found| {
            let path = directory.join(format!("{}-{}.acpkg", found.id, found.version));
            std::fs::write(&path, found.package()).expect("write the package");
            write_assets(&directory, found);
            path
        })
        .collect();
    write_index(&directory, &variable("ACLOUD_E2E_REGISTRY_URL"), &packages);
}

pub(super) fn write_index(directory: &Path, base: &str, packages: &[PathBuf]) {
    let signer = SigningKey::from_bytes(&[42; 32]);
    let (_, index, _) =
        build_signed_registry_index("Fixtures", base, packages, &signer).expect("signed index");
    let signature = sign_bytes(index.as_bytes(), &signer);
    for (name, content) in [
        ("index.json.sig", signature),
        ("index.json", index),
        ("public.key", hex::encode(signer.verifying_key().to_bytes())),
    ] {
        std::fs::write(directory.join(name), content).expect("write the registry");
    }
}

fn write_assets(directory: &Path, found: &Release) {
    for (name, content) in &found.assets {
        let path = directory.join(found.id).join(found.version).join(name);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("make the folder");
        std::fs::write(path, content).expect("write the asset");
    }
}
