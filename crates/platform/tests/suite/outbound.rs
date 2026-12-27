use std::time::Duration;

use acloud_base::net::is_public;
use acloud_platform::Outbound;

use crate::capture::Captured;
use crate::harness::{Env, NOTES};
use crate::web::{LOCAL, PRIVATE, Web};

const VALUE: &str = "hunter2-very-secret";

async fn started() -> (Web, Env) {
    let web = Web::start().await;
    web.names.answer("private.example.test", &[&[PRIVATE]]);
    let env = Env::with_outbound(web.outbound()).await;
    (web, env)
}

async fn get(env: &Env, url: &str, headers: &[&str]) -> String {
    let mut step = vec!["http", "get", url, "", "0"];
    step.extend_from_slice(headers);
    env.notes(&[&step]).await.remove(0)
}

async fn remember(env: &Env, host: &str) {
    let step: &[&str] = &["secret-set", "key", VALUE, host];
    assert_eq!(env.notes(&[step]).await, ["ok:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_approved_host_is_reached_and_gets_its_secret_which_the_plugin_never_sees() {
    let logs = Captured::start();
    let (web, env) = started().await;
    remember(&env, "api.example.test").await;

    let url = web.url("api.example.test", "/items");
    let line = get(
        &env,
        &url,
        &["authorization=bearer:key", "x-note=plain:here"],
    )
    .await;

    assert_eq!(line, "ok:200|hello");
    let head = web.seen()[0].head.clone();
    assert!(head.starts_with("GET /items "), "{head}");
    assert!(head.contains(&format!("authorization: Bearer {VALUE}")));
    assert!(head.contains("x-note: here"));
    assert!(!logs.text().contains(VALUE));
}

#[tokio::test(flavor = "multi_thread")]
async fn only_https_to_declared_and_approved_names_on_the_port_is_sent() {
    let (web, env) = started().await;
    let port = web.port;

    for url in [
        format!("http://api.example.test:{port}/"),
        format!("https://127.0.0.1:{port}/"),
        format!("https://[::1]:{port}/"),
        format!("https://2130706433:{port}/"),
        format!("https://[::ffff:127.0.0.1]:{port}/"),
        format!("https://[64:ff9b::7f00:1]:{port}/"),
        format!("https://someone@api.example.test:{port}/"),
        "https://api.example.test/".to_owned(),
        web.url("evil.example.test", "/"),
        web.url("ungranted.example.test", "/"),
        web.url("api.example.test.evil.test", "/"),
    ] {
        let line = get(&env, &url, &[]).await;
        assert!(line.starts_with("err:"), "{url} {line}");
    }
    let forged = get(
        &env,
        &web.url("api.example.test", "/"),
        &["host=plain:evil"],
    )
    .await;
    assert!(forged.starts_with("err:invalid:"), "{forged}");
    assert!(web.seen().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_that_leads_to_a_private_address_is_refused_each_time_it_is_resolved() {
    let (web, env) = started().await;
    let metadata = "169.254.169.254".parse().unwrap();
    web.names
        .answer("api.example.test", &[&[LOCAL], &[PRIVATE]]);
    web.names
        .answer("other.example.test", &[&[LOCAL, metadata]]);

    let first = get(&env, &web.url("api.example.test", "/"), &[]).await;
    let rebound = get(&env, &web.url("api.example.test", "/"), &[]).await;
    let mixed = get(&env, &web.url("other.example.test", "/"), &[]).await;
    let private = get(&env, &web.url("private.example.test", "/"), &[]).await;

    assert_eq!(first, "ok:200|hello");
    assert_eq!([rebound, mixed, private], ["err:denied:"; 3]);
    assert_eq!(web.seen().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_default_rules_refuse_a_name_that_leads_to_this_machine() {
    let web = Web::start().await;
    let strict = Outbound {
        permits: is_public,
        ..web.outbound()
    };
    let env = Env::with_outbound(strict).await;

    let line = get(&env, &web.url("api.example.test", "/"), &[]).await;

    assert_eq!(line, "err:denied:");
    assert!(web.seen().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn every_redirect_is_checked_again() {
    let (web, env) = started().await;
    let port = web.port;

    for (to, refused) in [
        (web.url("private.example.test", "/"), "err:denied:"),
        (web.url("ungranted.example.test", "/"), "err:denied:"),
        (format!("https://127.0.0.1:{port}/"), "err:denied:"),
        (format!("https://[::1]:{port}/"), "err:denied:"),
        (format!("https://[::ffff:127.0.0.1]:{port}/"), "err:denied:"),
        (
            format!("http://api.example.test:{port}/"),
            "err:invalid:only https",
        ),
        ("https://169.254.169.254/latest".to_owned(), "err:denied:"),
    ] {
        let url = web.url("api.example.test", &format!("/redirect?{to}"));
        assert_eq!(get(&env, &url, &[]).await, refused, "{to}");
    }
    assert_eq!(web.seen().len(), 7);
    let around = web.url("api.example.test", "/redirect?/redirect?/items");
    assert_eq!(get(&env, &around, &[]).await, "ok:200|hello");
    let endless = "/redirect?".repeat(7);
    let endless = get(&env, &web.url("api.example.test", &endless), &[]).await;
    assert!(endless.starts_with("err:limit:"), "{endless}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_goes_to_no_other_host_also_not_over_a_redirect() {
    let (web, env) = started().await;
    remember(&env, "api.example.test").await;
    let elsewhere = web.url("other.example.test", "/collect");

    let direct = get(&env, &elsewhere, &["x-key=secret:key"]).await;
    assert_eq!(direct, "err:denied:");
    assert!(web.seen().is_empty());

    for path in ["/redirect", "/keep"] {
        let url = web.url("api.example.test", &format!("{path}?{elsewhere}"));
        let headers = ["x-key=secret:key", "cookie=plain:session"];
        assert_eq!(get(&env, &url, &headers).await, "ok:200|hello");
    }
    let seen = web.seen();
    assert_eq!(seen.len(), 4);
    for followed in [&seen[1], &seen[3]] {
        assert!(followed.head.starts_with("GET /collect "));
        assert!(!followed.head.contains(VALUE), "{}", followed.head);
        assert!(!followed.head.contains("cookie"), "{}", followed.head);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn bodies_go_out_from_blobs_and_large_answers_come_back_as_blobs() {
    let (web, env) = started().await;
    let url = web.url("api.example.test", "/upload");

    let lines = env
        .notes(&[
            &["upload", "a.txt", "from a ", "blob"],
            &["http", "post", &url, "b:last", "0"],
            &["http", "put", &url, "t:inline", "0"],
            &["http", "post", &url, "b:of-somebody-else", "0"],
        ])
        .await;
    let big = get(&env, &web.url("api.example.test", "/big"), &[]).await;

    assert_eq!(lines[1..3], ["ok:200|hello", "ok:200|hello"]);
    assert_eq!(lines[3], "err:not-found:");
    let bodies: Vec<String> = web.seen().iter().map(|seen| seen.body.clone()).collect();
    assert_eq!(bodies[..2], ["from a blob", "inline"]);
    assert!(
        big.starts_with("ok:200|blob:") && big.ends_with(":big:2000"),
        "{big}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn size_time_and_number_of_requests_are_limited() {
    let (web, env) = started().await;
    let huge = get(&env, &web.url("api.example.test", "/huge"), &[]).await;
    assert!(huge.starts_with("err:limit:"), "{huge}");
    let slow = web.url("api.example.test", "/slow");
    let lines = env.notes(&[&["http", "get", &slow, "", "200"]]).await;
    assert!(lines[0].starts_with("err:limit:"), "{lines:?}");

    let url = web.url("api.example.test", "/");
    let step: &[&str] = &["http", "get", &url, "", "0"];
    let lines = env.notes(&vec![step; 33]).await;

    assert!(lines[..32].iter().all(|line| line == "ok:200|hello"));
    assert!(lines[32].starts_with("err:limit:"), "{}", lines[32]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_has_a_budget_per_minute_and_sends_nothing_inside_a_transaction() {
    let web = Web::start().await;
    let outbound = Outbound {
        calls_per_minute: 2,
        ..web.outbound()
    };
    let env = Env::with_outbound(outbound).await;
    let url = web.url("api.example.test", "/");
    let step: &[&str] = &["http", "get", &url, "", "0"];

    let held = env.notes(&[&["begin"], step, &["rollback"]]).await;
    assert_eq!(held[1], "err:invalid:not inside a transaction");
    assert!(web.seen().is_empty());

    let first = env.notes(&[step, step, step]).await;
    let next = env.notes(&[step]).await;
    assert_eq!(first[..2], ["ok:200|hello", "ok:200|hello"]);
    assert!(first[2].starts_with("err:limit:") && next[0].starts_with("err:limit:"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_that_only_reads_may_still_fetch() {
    let (web, env) = started().await;
    let url = web.url("api.example.test", "/items");
    let step: &[&str] = &["http", "get", &url, "", "0"];
    let mut call = env.invocation(NOTES, env.ada, "main", &[step]);
    call.caller.read_only = true;

    let lines = env.call(call, Duration::from_secs(20)).await.unwrap();

    assert_eq!(lines, ["ok:200|hello"]);
}
