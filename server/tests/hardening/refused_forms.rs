use laravel::http::Method;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

const TYPED: &str = "typed-by-a-person-and-kept-by-nobody";
const FIELDS: [&str; 12] = [
    "apiKey",
    "clientSecret",
    "code",
    "credential",
    "currentPassword",
    "id",
    "login",
    "name",
    "password",
    "secret",
    "token",
    "value",
];
const TAKE_SECRETS: [&str; 10] = [
    "POST /account/security/confirm/passkey",
    "POST /admin/sso/providers",
    "POST /admin/users",
    "POST /files/1/shares",
    "POST /invite/1",
    "POST /login/passkey",
    "PUT /account/security/totp",
    "PUT /admin/ai",
    "PUT /admin/plugins/1/component-secrets",
    "PUT /admin/sending",
];

fn writing_routes() -> Vec<(Method, String)> {
    include_str!("../../../crates/api/routes.toml")
        .lines()
        .filter_map(|line| line.strip_prefix('"')?.split_once('"'))
        .filter_map(|(key, _)| key.split_once(' '))
        .filter(|(method, _)| *method != "GET")
        .map(|(method, path)| (method.parse().expect("a method"), with_numbers(path)))
        .collect()
}

fn with_numbers(path: &str) -> String {
    path.split('/')
        .map(|part| if part.starts_with('{') { "1" } else { part })
        .collect::<Vec<_>>()
        .join("/")
}

#[laravel::test(app = support::app)]
async fn no_refused_form_leaves_what_was_typed_in_the_session(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let typed: Value = FIELDS.iter().map(|field| (*field, json!(TYPED))).collect();
    let mut refused = Vec::new();
    let mut kept = Vec::new();
    for (method, path) in writing_routes() {
        for by_guest in [false, true] {
            let request = app
                .request(method.clone(), &path)
                .from("/files")
                .json(&typed)
                .header("accept", "text/html");
            let answer = if by_guest {
                request.await
            } else {
                request.acting_as(&admin).await
            };
            if answer.session("errors").is_some() {
                refused.push(format!("{method} {path}"));
            }
            if answer.session("_old_input").is_some() {
                kept.push(format!("{method} {path}"));
            }
        }
    }

    for form in TAKE_SECRETS {
        assert!(
            refused.iter().any(|name| name == form),
            "{form}: {refused:#?}"
        );
    }
    assert!(kept.is_empty(), "{kept:#?}");
}
