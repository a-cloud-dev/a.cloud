pub const JS_DIR: &str = "server/resources/js";
pub const PAGES_DIR: &str = "server/resources/js/pages";
pub const GENERATED_TYPES: &str = "server/resources/js/types/api.ts";
pub const ROUTES_DIR: &str = "server/src/routes";
pub const HANDLERS_DIR: &str = "server/src/http/handlers";
pub const ROUTE_DIRS: [&str; 2] = [ROUTES_DIR, "crates/nextcloud/src/routes"];
pub const HANDLER_DIRS: [&str; 2] = [HANDLERS_DIR, "crates/nextcloud/src/handlers"];
pub const FRAMEWORK_DIRS: [&str; 2] = ["server/src", "crates/nextcloud/src"];
pub const COMPOSITION_FILE: &str = "server/src/http/server/mod.rs";
pub const DOCS: &str = "https://laravel.com/rust (docs/routing.md and docs/handlers.md of the installed laravel-rust package)";
pub const TS_EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts"];

pub fn is_test_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.contains(".test.") || name.contains(".spec.") || rel.split('/').any(|p| p == "__tests__")
}

pub const PROTOCOL_PREFIXES: &[&str] = &[
    "/remote.php",
    "/ocs/",
    "/index.php/",
    "/status.php",
    "/.well-known/",
    "/up",
];
