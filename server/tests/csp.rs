#![expect(clippy::expect_used)]

use crate::support;
use laravel::testing::prelude::*;

const ASSETS: &str = "public/build/assets";

fn header(response: &laravel::testing::TestResponse, name: &str) -> String {
    response.header(name).unwrap_or_default().to_owned()
}

fn policy(response: &laravel::testing::TestResponse) -> String {
    header(response, "content-security-policy")
}

struct Probe(std::path::PathBuf);

impl Probe {
    fn new(name: &str, bytes: &[u8]) -> Self {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(ASSETS);
        std::fs::create_dir_all(&directory).expect("assets directory");
        let path = directory.join(name);
        std::fs::write(&path, bytes).expect("probe file");

        Self(path)
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn secure_cloud() -> Application {
    support::app_with_envs([("APP_URL", "https://cloud.test")])
}

#[laravel::test(app = secure_cloud)]
async fn under_https_every_cookie_is_for_https_alone(app: Application) {
    let response = app.get("/login").await;
    let cookies: Vec<&str> = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect();

    assert!(
        cookies.iter().all(|cookie| cookie.contains("; Secure")),
        "{cookies:?}"
    );
    let session = cookies
        .iter()
        .find(|cookie| cookie.starts_with("__Host-acloud_session="));
    let session = session.unwrap_or_else(|| panic!("{cookies:?}"));
    assert!(
        session.contains("; Path=/") && !session.contains("Domain"),
        "{session}"
    );
}

#[laravel::test(app = support::app)]
async fn ordinary_pages_keep_the_strict_policy(app: Application) {
    let alice = support::member(&app, "alice", false).await;

    for path in ["/files", "/account", "/login"] {
        let response = app.get(path).acting_as(&alice).await;
        let text = policy(&response);

        assert!(!text.contains("wasm-unsafe-eval"), "{path}: {text}");
        assert!(!text.contains("worker-src"), "{path}: {text}");
        assert!(text.contains("script-src 'nonce-") && text.contains("'strict-dynamic'"));
        assert!(!text.contains("'unsafe-eval'"), "{path}: {text}");
    }
}

#[laravel::test(app = support::app)]
async fn a_stylesheet_is_asked_for_at_once_and_holds_nothing_back(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let page = app.get("/files").acting_as(&alice).await.text().to_owned();
    let tags = |mark: &str| page.lines().filter(|line| line.contains(mark)).count();

    assert!(page.contains("<script type=\"module\""), "{page}");
    assert!(tags("rel=\"stylesheet\"") > 0, "{page}");
    assert_eq!(tags("&quot;stylesheet"), 0, "{page}");
    assert_eq!(
        tags("rel=\"stylesheet\""),
        tags("rel=\"stylesheet\" media=\"not all\"")
    );
    assert_eq!(
        tags("rel=\"stylesheet\""),
        tags("rel=\"preload\" as=\"style\"")
    );
}

#[laravel::test(app = support::app)]
async fn built_assets_have_their_type_and_precompressed_variants(app: Application) {
    let _plain = Probe::new("csp-probe-script.js", b"console.log(1);");
    let _brotli = Probe::new("csp-probe-script.js.br", b"brotli bytes");
    let _gzip = Probe::new("csp-probe-script.js.gz", b"gzip bytes");

    let plain = app.get("/build/assets/csp-probe-script.js").await;
    plain.assert_ok();
    assert!(header(&plain, "cache-control").contains("immutable"));
    let brotli = app
        .get("/build/assets/csp-probe-script.js")
        .header("accept-encoding", "br")
        .await;
    brotli.assert_ok().assert_header("content-encoding", "br");
    assert_eq!(header(&brotli, "content-type"), "text/javascript");
    let gzip = app
        .get("/build/assets/csp-probe-script.js")
        .header("accept-encoding", "gzip")
        .await;
    gzip.assert_ok().assert_header("content-encoding", "gzip");
}

#[laravel::test(app = support::app)]
async fn the_favicon_is_kept_under_the_number_of_its_edition_only(app: Application) {
    let numbered = app.get("/favicon.svg?v=3").await;
    numbered.assert_ok();
    assert!(header(&numbered, "cache-control").contains("immutable"));
    for asked in ["/favicon.svg", "/favicon.svg?v=", "/favicon.svg?w=3"] {
        let plain = app.get(asked).await;
        plain.assert_ok();
        assert!(
            !header(&plain, "cache-control").contains("immutable"),
            "{asked}"
        );
    }
}
