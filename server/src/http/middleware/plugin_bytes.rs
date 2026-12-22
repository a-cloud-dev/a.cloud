use laravel::http::header::{HeaderName, HeaderValue};
use laravel::http::{Next, Request, Response, StatusCode, middleware};
use percent_encoding::percent_decode_str;

const PLUGIN_POLICY: &str = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline' 'wasm-unsafe-eval' blob:; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; frame-ancestors 'self'";
const RUNNING_DESTINATIONS: [&str; 10] = [
    "worker",
    "sharedworker",
    "serviceworker",
    "audioworklet",
    "paintworklet",
    "script",
    "document",
    "frame",
    "object",
    "embed",
];

fn carries_plugin_bytes(path: &str) -> bool {
    let decoded = percent_decode_str(path)
        .decode_utf8_lossy()
        .to_ascii_lowercase();
    let mut segments = decoded
        .split('/')
        .filter(|segment| !matches!(*segment, "" | "."));

    match segments.next() {
        Some("plugin-assets" | "suite-plugins") => true,
        Some("admin") => {
            segments.next() == Some("store")
                && segments.next() == Some("catalog")
                && segments.nth(1) == Some("readme")
        }
        _ => false,
    }
}

fn would_run(request: &Request) -> bool {
    request
        .header("sec-fetch-dest")
        .is_some_and(|destination| RUNNING_DESTINATIONS.contains(&destination))
}

fn isolate(response: &mut Response) {
    for (name, value) in [
        ("content-security-policy", PLUGIN_POLICY),
        ("x-content-type-options", "nosniff"),
    ] {
        response.headers_mut().insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    response.headers_mut().append(
        HeaderName::from_static("vary"),
        HeaderValue::from_static("sec-fetch-dest"),
    );
}

#[middleware]
pub async fn isolate_plugin_bytes(request: Request, next: Next) -> Response {
    if !carries_plugin_bytes(request.path()) {
        return next.run(request).await;
    }
    let mut response = if would_run(&request) {
        let mut refused = Response::new((StatusCode::FORBIDDEN, ""));
        refused.headers_mut().insert(
            HeaderName::from_static("cache-control"),
            HeaderValue::from_static("no-store"),
        );
        refused
    } else {
        next.run(request).await
    };
    isolate(&mut response);
    response
}

#[cfg(test)]
mod tests {
    use super::carries_plugin_bytes;

    #[test]
    fn plugin_paths_are_found_however_they_are_spelled() {
        for path in [
            "/plugin-assets/a/1/x.js",
            "//plugin-assets/a/1/x.js",
            "/./suite-plugins/wiki/README.md",
            "/Suite%2DPlugins/wiki/README.md",
            "/suite-plugins%2Fwiki%2Fassets%2Ficon.svg",
            "/admin/store/catalog/forms/readme",
        ] {
            assert!(carries_plugin_bytes(path), "{path}");
        }
        for path in [
            "/build/assets/a.js",
            "/files",
            "/admin/store/catalog",
            "/apps/plugin-assets",
        ] {
            assert!(!carries_plugin_bytes(path), "{path}");
        }
    }
}
