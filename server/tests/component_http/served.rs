use acloud_core::Cloud;
use acloud_plugins::sha256_hex;
use app::support::Account;
use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;
use tower::ServiceExt;

use super::fixtures::Fixture;
use super::world::{World, package};
use crate::support;
use acloud_core::iam::By;

const TEST: By<'static> = By::System("test");

mod alone;
mod busy;
mod leaving;
mod own_password;
mod second;
mod unheard;

const PLUGIN: &str = "served";
const SYNC: &str = "/remote.php/dav/served";
const OWN: &str = "/served";
const FIND: &str = "/.well-known/served";
const WITHHELD: &str = "/remote.php/dav/withheld";

fn sections(paths: &[&str]) -> String {
    let serves: String = paths
        .iter()
        .map(|path| {
            let more = if path.starts_with("/.well-known") {
                "redirect = \"/remote.php/dav/\"\n"
            } else if *path == SYNC {
                "post = true\n"
            } else {
                ""
            };
            format!("[[serves]]\npath = \"{path}\"\nname = {{ en = \"Sync\" }}\n{more}")
        })
        .collect();
    format!(
        "[capabilities]\nscopes = [\"acloud:platform/identity\"]\n{serves}\
         [dav]\ncompliance = [\"served-sync\"]\n\
         [[dav.principal]]\nnamespace = \"urn:example:served\"\nname = \"home-set\"\n\
         href = [\"{SYNC}/{{user}}/\"]\n\
         [[dav.principal]]\nnamespace = \"urn:example:served\"\nname = \"address-set\"\n\
         href = [\"mailto:{{email}}\", \"principal:principals/users/{{account}}\"]\n"
    )
}

struct Doors {
    world: World,
    router: Router,
    basic: String,
}

struct Answered {
    status: u16,
    headers: HeaderMap,
    body: String,
}

impl Answered {
    fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    }
}

fn basic(account: &Account, secret: &str) -> String {
    let pair = format!("{}:{secret}", account.user.username);
    format!("Basic {}", STANDARD.encode(pair))
}

async fn grant(world: &World, digest: &str, capability: &str, resource: Option<&str>) {
    let body = json!({
        "plugin": PLUGIN, "digest": digest,
        "capability": capability, "resource": resource, "granted": true,
    });
    let (status, body) = world
        .admin_send("PUT", "/admin/plugins/components/grants", body)
        .await;
    assert_eq!(status, 302, "{body}");
}

async fn doors() -> Doors {
    doors_of(World::new().await).await
}

async fn doors_of(world: World) -> Doors {
    let paths = [SYNC, OWN, FIND, WITHHELD];
    let digest = world
        .install_asking(PLUGIN, "1.0.0", Fixture::Served, &sections(&paths))
        .await;
    grant(&world, &digest, "acloud:platform/identity", None).await;
    for path in [SYNC, OWN, FIND] {
        grant(&world, &digest, "serve", Some(path)).await;
    }
    let body = json!({
        "artifacts": [{ "plugin": PLUGIN, "digest": digest }],
        "expectedRevision": world.revision().await,
    });
    let (status, body) = world
        .admin_send("POST", "/admin/plugins/components/activate", body)
        .await;
    assert_eq!(status, 302, "{body}");
    signed_in(world).await
}

async fn signed_in(world: World) -> Doors {
    let cloud = world.app.resolve::<Cloud>().await;
    let router = app::http::server::router(&world.app, &cloud);
    let secret = support::app_password(&world.app, &world.member).await;
    let basic = basic(&world.member, &secret);
    Doors {
        world,
        router,
        basic,
    }
}

impl Doors {
    async fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
    ) -> Answered {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "cloud.test")
            .header("x-acloud-zone", "admin");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::from(body)).expect("a request");
        let response = self.router.clone().oneshot(request).await.expect("answer");
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("a body");
        Answered {
            status,
            headers,
            body: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    async fn ask(&self, method: &str, path: &str, headers: &[(&str, &str)]) -> Answered {
        let mut all = vec![("authorization", self.basic.as_str())];
        all.extend_from_slice(headers);
        self.send(method, path, &all, Vec::new()).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_an_app_password_opens_a_path_and_the_app_never_sees_it() {
    let doors = doors().await;
    let path = format!("{SYNC}/a%20b/");

    let account = basic(&doors.world.member, support::PASSWORD);
    for headers in [
        vec![],
        vec![("authorization", "Basic bm86d2F5")],
        vec![("authorization", account.as_str())],
    ] {
        let refused = doors.send("PROPFIND", &path, &headers, Vec::new()).await;
        assert_eq!(refused.status, 401, "{}", refused.body);
        assert!(refused.header("www-authenticate").starts_with("Basic"));
        assert!(refused.body.contains("app password"), "{}", refused.body);
    }
    let german = [("accept-language", "de-DE,de;q=0.9")];
    let refused = doors.send("PROPFIND", &path, &german, Vec::new()).await;
    assert!(refused.body.contains("App-Passwort"), "{}", refused.body);

    let sent = [
        ("depth", "1"),
        ("cookie", "session=1"),
        ("x-csrf-token", "t"),
    ];
    let answered = doors.ask("MKCALENDAR", &path, &sent).await;
    assert_eq!(answered.status, 207, "{}", answered.body);
    let who = format!("who {}\n", doors.world.member.user.id);
    for expected in ["MKCALENDAR /remote.php/dav/served/a b/ ", &who, "depth=1\n"] {
        assert!(answered.body.contains(expected), "{}", answered.body);
    }
    for secret in ["authorization", "cookie", "csrf"] {
        assert!(!answered.body.contains(secret), "{}", answered.body);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_cannot_act_in_a_browser() {
    let doors = doors().await;

    let hostile = doors.ask("GET", &format!("{OWN}/hostile"), &[]).await;

    assert_eq!(hostile.status, 200, "{}", hostile.body);
    assert_eq!(hostile.header("content-type"), "application/octet-stream");
    assert_eq!(
        hostile.header("content-security-policy"),
        "sandbox; default-src 'none'"
    );
    assert_eq!(hostile.header("x-content-type-options"), "nosniff");
    assert_eq!(
        hostile.header("cross-origin-resource-policy"),
        "same-origin"
    );
    assert_eq!(hostile.header("etag"), "\"one\"");
    for forbidden in [
        "set-cookie",
        "refresh",
        "service-worker-allowed",
        "access-control-allow-origin",
        "strict-transport-security",
        "clear-site-data",
    ] {
        assert!(!hostile.headers.contains_key(forbidden), "{forbidden}");
    }
    for loaded in [
        ("service-worker", "script"),
        ("sec-fetch-dest", "script"),
        ("sec-fetch-site", "cross-site"),
    ] {
        let refused = doors.ask("GET", &format!("{OWN}/page"), &[loaded]).await;
        assert_eq!(refused.status, 403, "{loaded:?}");
    }
    let outside = doors.ask("GET", &format!("{OWN}/go?/logout"), &[]).await;
    assert_eq!((outside.status, outside.header("location")), (302, ""));
    let inside = format!("{OWN}/go?{SYNC}/a");
    let inside = doors.ask("GET", &inside, &[]).await;
    assert_eq!(inside.header("location"), format!("{SYNC}/a"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_is_read_once_and_a_destination_stays_at_home() {
    let doors = doors().await;
    let from = format!("{OWN}/a");

    for refused in [
        "https://evil.test/served/b",
        "http://cloud.test/remote.php/dav/files/x",
        "/served/%2e%2e/login",
        "/servedx",
    ] {
        let answered = doors.ask("MOVE", &from, &[("destination", refused)]).await;
        assert_eq!(answered.status, 403, "{refused}: {}", answered.body);
    }
    let sent = [("destination", "http://cloud.test/served/b%20c")];
    let moved = doors.ask("MOVE", &from, &sent).await;
    assert!(
        moved.body.contains("destination=/served/b c"),
        "{}",
        moved.body
    );

    for elsewhere in [
        "/served/%2e%2e/remote.php/dav/files/x",
        "/SERVED/a",
        "//served/a",
        "/servedx",
        "/remote.php/dav/withheld/a",
    ] {
        let answered = doors.ask("PROPFIND", elsewhere, &[]).await;
        assert!(!answered.body.contains("who "), "{elsewhere}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn large_bodies_cross_in_both_directions() {
    let doors = doors().await;
    let basic = [("authorization", doors.basic.as_str())];

    let answered = doors.ask("REPORT", &format!("{SYNC}/large"), &[]).await;
    assert_eq!(
        (answered.status, answered.body.len()),
        (207, 3 * 1024 * 1024)
    );

    for (body, seen) in [
        (vec![b'a'; 2 * 1024 * 1024], "text 2097152 "),
        (vec![b'a'; 6 * 1024 * 1024], "blob 6291456"),
        (vec![0xff; 100], "bytes 100"),
        (vec![0xff; 1024 * 1024], "blob 1048576"),
    ] {
        let answered = doors.send("PUT", &format!("{SYNC}/a"), &basic, body).await;
        assert!(answered.body.contains(seen), "{seen}: {}", answered.status);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn discovery_names_what_apps_declare() {
    let doors = doors().await;
    let cloud = doors.world.app.resolve::<Cloud>().await;
    let found = doors.send("GET", FIND, &[], Vec::new()).await;
    assert_eq!(
        (found.status, found.header("location")),
        (301, "/remote.php/dav/")
    );
    let options = doors.send("OPTIONS", SYNC, &[], Vec::new()).await;
    assert_eq!(options.header("dav"), "1, 3, served-sync");
    assert!(options.header("allow").contains(" POST,"));
    let withheld = doors.send("OPTIONS", WITHHELD, &[], Vec::new()).await;
    assert!(!withheld.header("allow").contains("POST"));
    let core = doors
        .send("OPTIONS", "/remote.php/dav/", &[], Vec::new())
        .await;
    assert!(
        core.header("dav").contains("served-sync"),
        "{}",
        core.header("dav")
    );

    let principal = format!(
        "/remote.php/dav/principals/users/{}/",
        doors.world.member.user.username
    );
    let ask = br#"<d:propfind xmlns:d="DAV:" xmlns:x="urn:example:served"><d:prop><x:home-set/><x:address-set/></d:prop></d:propfind>"#;
    let basic = [("authorization", doors.basic.as_str()), ("depth", "0")];
    let answered = doors
        .send("PROPFIND", &principal, &basic, ask.to_vec())
        .await;
    let home = format!(
        "<home-set xmlns=\"urn:example:served\"><d:href>{SYNC}/{}/</d:href></home-set>",
        doors.world.member.user.username
    );
    let own_account = format!(
        "<address-set xmlns=\"urn:example:served\"><d:href>principal:principals/users/{}</d:href></address-set>",
        doors.world.member.user.username
    );
    assert!(answered.body.contains(&home), "{}", answered.body);
    assert!(answered.body.contains(&own_account), "{}", answered.body);

    let id = doors.world.member.user.id;
    let confirmed = cloud.users.confirm_email(&TEST, id);
    confirmed.await.ok();
    let answered = doors
        .send("PROPFIND", &principal, &basic, ask.to_vec())
        .await;
    assert!(answered.body.contains(&own_account), "{}", answered.body);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_withdrawn_app_and_a_removed_person_are_out_with_the_next_request() {
    let doors = doors().await;
    let cloud = doors.world.app.resolve::<Cloud>().await;
    let path = format!("{SYNC}/a");
    assert_eq!(doors.ask("PROPFIND", &path, &[]).await.status, 207);

    let desired = format!("/admin/plugins/{PLUGIN}/component-desired");
    let (status, body) = doors
        .world
        .admin_send("PUT", &desired, json!({ "enabled": false }))
        .await;
    assert_eq!(status, 302, "{body}");
    let off = doors.ask("PROPFIND", &path, &[]).await;
    assert!(!off.body.contains("who "), "{}", off.body);
    assert_ne!(off.status, 207);

    let (status, body) = doors
        .world
        .admin_send("PUT", &desired, json!({ "enabled": true }))
        .await;
    assert_eq!(status, 302, "{body}");
    let gone = cloud.users.delete(&TEST, doors.world.member.user.id);
    gone.await.expect("removed");
    assert_eq!(doors.ask("PROPFIND", &path, &[]).await.status, 401);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_has_one_app_and_the_core_keeps_its_own() {
    let doors = doors().await;
    for (number, (id, path, told)) in [
        ("thief", SYNC.to_owned(), "already answers"),
        ("thief", format!("{SYNC}/deeper"), "already answers"),
        ("thief", "/remote.php/dav/files".to_owned(), "serves"),
        ("thief", "/login".to_owned(), "serves"),
        ("build", "/build".to_owned(), "serves"),
        ("mcp", "/mcp".to_owned(), "serves"),
        ("thief", "/.well-known/webfinger".to_owned(), "serves"),
    ]
    .into_iter()
    .enumerate()
    {
        let version = format!("1.0.{number}");
        let sections = format!(
            "[capabilities]\nscopes = [\"acloud:platform/identity\"]\n[[serves]]\npath = \"{path}\"\nname = {{ en = \"Sync\" }}\n"
        );
        let package = package(id, &version, Fixture::Served, &sections, &[]);
        let (status, body) = doors.world.submit(id, &version, &package).await;
        assert_ne!(status, 200, "{path} {}", sha256_hex(&package));
        assert!(body.contains(told), "{path}: {body}");
    }
}
