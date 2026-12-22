use laravel::testing::prelude::*;

use crate::component_http::world::{FRONT, World};

fn path(rest: &str) -> String {
    format!("/plugins/{FRONT}/api/{rest}")
}

#[tokio::test(flavor = "multi_thread")]
async fn headers_cookies_and_csrf_stay_on_the_platform_side() {
    let (world, _) = World::serving().await;

    let echoed = world
        .app
        .post(path("echo?a=1"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("authorization", "Bearer secret-value")
        .header("cookie", "private=secret-value")
        .header("x-csrf-token", "secret-value")
        .header("x-plugin-note", "kept")
        .body("payload")
        .await;
    let text = echoed.text();
    assert_eq!(echoed.status().as_u16(), 200, "{text}");
    assert!(text.starts_with("post a=1\n"), "{text}");
    assert!(text.contains("x-plugin-note=kept"), "{text}");
    assert!(text.ends_with("\npayload"), "{text}");
    for leaked in ["secret-value", "cookie", "authorization", "csrf"] {
        assert!(!text.contains(leaked), "{text}");
    }

    let hostile = world
        .app
        .get(path("hostile"))
        .acting_as(&world.member)
        .await;
    assert_eq!(hostile.status().as_u16(), 200);
    assert!(
        hostile
            .header("content-security-policy")
            .is_some_and(|policy| policy.contains("sandbox") && !policy.contains('*'))
    );
    assert_eq!(hostile.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(hostile.header("access-control-allow-origin"), None);
    assert!(hostile.cookie("session=stolen").is_none());
    assert!(
        hostile
            .header("set-cookie")
            .is_none_or(|cookie| !cookie.contains("stolen"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn redirects_other_sites_and_oversized_bodies_are_refused() {
    let (world, _) = World::serving().await;
    let get = async |rest: &str| {
        world
            .app
            .get(path(rest))
            .acting_as(&world.member)
            .header("accept", "application/json")
            .await
            .status()
            .as_u16()
    };

    assert_eq!(get(&format!("redirect?{}", path("lamp"))).await, 302);
    assert_eq!(get("redirect?https://elsewhere.example/").await, 502);
    assert_eq!(get("redirect?/admin/users").await, 502);
    assert_eq!(get("status?101").await, 502);

    for (method_site, expected) in [("cross-site", 403), ("same-site", 403), ("none", 403)] {
        let response = world
            .app
            .post(path("echo"))
            .acting_as(&world.member)
            .header("sec-fetch-site", method_site)
            .header("accept", "application/json")
            .await;
        assert_eq!(response.status().as_u16(), expected, "{method_site}");
    }
    let other_site = world
        .app
        .get(path("echo"))
        .acting_as(&world.member)
        .header("sec-fetch-site", "cross-site")
        .header("accept", "application/json")
        .await;
    assert_eq!(other_site.status().as_u16(), 403);

    let accepted = world
        .app
        .post(path("echo"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .body(vec![b'a'; 256 * 1024])
        .await;
    assert_eq!(accepted.status().as_u16(), 200);
    assert_eq!(accepted.text().matches('a').count() / 1024, 256);

    let large = world
        .app
        .post(path("echo"))
        .acting_as(&world.member)
        .header("accept", "application/json")
        .body(vec![b'a'; 256 * 1024 + 1])
        .await;
    assert_eq!(large.status().as_u16(), 413);
}
