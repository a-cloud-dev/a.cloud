use acloud_core::net::is_public;
use acloud_platform::{Outbound, PictureError, Pictures};

use crate::web::{PRIVATE, Web};

async fn loaded(pictures: &Pictures, address: &str) -> Result<&'static str, PictureError> {
    pictures.fetch(address).await.map(|p| p.media_type)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_is_loaded_without_cookies_or_referrer_and_by_what_it_is() {
    let web = Web::start().await;
    let pictures = Pictures::new(&web.outbound()).unwrap();

    let found = loaded(&pictures, &web.url("api.example.test", "/gif")).await;
    let upgraded = web
        .url("api.example.test", "/gif")
        .replace("https://", "http://");
    let again = loaded(&pictures, &upgraded).await;
    let page = loaded(&pictures, &web.url("api.example.test", "/items")).await;

    assert_eq!([found, again], [Ok("image/gif"); 2]);
    assert_eq!(page, Err(PictureError::Failed));
    for seen in web.seen() {
        let head = seen.head.to_lowercase();
        assert!(
            !head.contains("cookie:") && !head.contains("referer:"),
            "{head}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn addresses_that_lead_inwards_are_refused_also_after_a_redirect_and_a_new_lookup() {
    let web = Web::start().await;
    web.names.answer("private.example.test", &[&[PRIVATE]]);
    let pictures = Pictures::new(&web.outbound()).unwrap();
    let port = web.port;

    for address in [
        format!("https://127.0.0.1:{port}/gif"),
        format!("https://[::1]:{port}/gif"),
        format!("https://2130706433:{port}/gif"),
        format!("https://someone@api.example.test:{port}/gif"),
        "https://api.example.test/gif".to_owned(),
        "file:///etc/hosts".to_owned(),
        "data:image/gif;base64,R0lGODlh".to_owned(),
        web.url("private.example.test", "/gif"),
        web.url(
            "api.example.test",
            &format!("/redirect?{}", web.url("private.example.test", "/gif")),
        ),
        web.url(
            "api.example.test",
            &format!("/redirect?https://169.254.169.254:{port}/latest"),
        ),
    ] {
        assert!(loaded(&pictures, &address).await.is_err(), "{address}");
    }
    assert!(
        web.seen()
            .iter()
            .all(|s| s.head.starts_with("GET /redirect"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_default_rules_refuse_this_machine_and_large_or_slow_answers_end() {
    let web = Web::start().await;
    let strict = Outbound {
        permits: is_public,
        ..web.outbound()
    };

    let refused = loaded(
        &Pictures::new(&strict).unwrap(),
        &web.url("api.example.test", "/gif"),
    )
    .await;
    let endless = "/redirect?".repeat(7);
    let pictures = Pictures::new(&web.outbound()).unwrap();
    let chased = loaded(&pictures, &web.url("api.example.test", &endless)).await;

    assert!(refused.is_err());
    assert_eq!(chased, Err(PictureError::Failed));
}
