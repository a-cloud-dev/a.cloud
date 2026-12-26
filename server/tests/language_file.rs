#![expect(clippy::expect_used)]

use crate::support;
use laravel::testing::prelude::*;

const MANIFEST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/public/build/manifest.json");

fn chunk(source: &str) -> String {
    let text = std::fs::read_to_string(MANIFEST).expect("built frontend");
    let manifest: serde_json::Value = serde_json::from_str(&text).expect("manifest");
    let file = manifest[source]["file"].as_str().expect(source);
    format!("/build/{file}")
}

#[laravel::test(app = support::app)]
async fn the_document_asks_for_the_language_file_of_the_person(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    let page = app
        .get("/files")
        .header("cookie", "acloud.locale=de")
        .acting_as(&alice)
        .await;

    let text = page.text();
    assert!(text.contains(&chunk("resources/js/i18n/de/base.ts")));
    assert!(!text.contains(&chunk("resources/js/i18n/en/base.ts")));
    assert!(!text.contains(&chunk("resources/js/i18n/de/administration.ts")));
}

#[laravel::test(app = support::app)]
async fn only_an_administration_page_asks_for_the_administration_texts(app: Application) {
    let ada = support::member(&app, "ada", true).await;

    let page = app
        .get("/admin/users")
        .header("accept-language", "en-GB,en;q=0.9")
        .acting_as(&ada)
        .await;

    page.assert_ok();
    let text = page.text();
    assert!(text.contains(&chunk("resources/js/i18n/en/base.ts")));
    assert!(text.contains(&chunk("resources/js/i18n/en/administration.ts")));
}
