use crate::support;
use laravel::testing::prelude::*;

const PLUGIN_POLICY: &str = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline' 'wasm-unsafe-eval' blob:; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; frame-ancestors 'self'";
const REFUSED: [&str; 9] = [
    "worker",
    "sharedworker",
    "serviceworker",
    "audioworklet",
    "paintworklet",
    "script",
    "document",
    "object",
    "embed",
];
fn plugin_app() -> Application {
    app::testing::configure()
        .with_envs([("ACLOUD_TRUST_ZONE_HEADER", "true")])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

async fn assert_isolated(app: &Application, url: &str) {
    for destination in ["image", "iframe", "empty"] {
        let served = app.get(url).header("sec-fetch-dest", destination).await;
        served.assert_ok();
        served.assert_header("content-security-policy", PLUGIN_POLICY);
        served.assert_header("x-content-type-options", "nosniff");
        assert!(
            served
                .headers()
                .get_all("vary")
                .iter()
                .any(|value| value == "sec-fetch-dest")
        );
    }
    for destination in REFUSED {
        let refused = app.get(url).header("sec-fetch-dest", destination).await;
        refused.assert_forbidden();
        refused.assert_header("content-security-policy", PLUGIN_POLICY);
        refused.assert_header("x-content-type-options", "nosniff");
    }
}

#[laravel::test(app = plugin_app)]
async fn static_suite_plugin_files_are_isolated_however_the_path_is_spelled(app: Application) {
    let icon = "suite-plugins/projects/assets/icon.svg";
    for url in [
        format!("/{icon}"),
        format!("//{icon}"),
        "/suite%2Dplugins/projects/assets/icon.svg".to_owned(),
        "/./suite-plugins/projects/assets/icon.svg".to_owned(),
    ] {
        assert_isolated(&app, &url).await;
    }
}

#[laravel::test(app = plugin_app)]
async fn workers_built_from_the_core_keep_their_policy(app: Application) {
    let response = app
        .get("/build/assets/engine-worker.js")
        .header("sec-fetch-dest", "worker")
        .await;
    response.assert_header(
        "content-security-policy",
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'",
    );
}
