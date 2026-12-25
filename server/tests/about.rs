use crate::support;
use laravel::testing::prelude::*;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[laravel::test(app = support::app)]
async fn a_guest_learns_the_version_and_where_its_source_is(app: Application) {
    app.get("/about")
        .await
        .assert_ok()
        .assert_inertia()
        .component("About")
        .equals("about.version", VERSION)
        .equals(
            "about.sourceUrl",
            format!("https://github.com/a-cloud-dev/a.cloud/tree/v{VERSION}"),
        );
}

#[laravel::test(app = support::app)]
async fn a_guest_reads_the_licences_of_the_software_inside(app: Application) {
    let response = app.get("/about/licences").await;

    response.assert_ok();
    assert_eq!(
        response.header("content-type"),
        Some("text/plain; charset=utf-8")
    );
    let text = response.text();
    for wanted in ["\ntokio 1.", "\nreact 1", "\nRust standard library "] {
        assert!(text.contains(wanted), "{wanted}");
    }
    assert!(text.contains("Mozilla Public License Version 2.0"));
}
