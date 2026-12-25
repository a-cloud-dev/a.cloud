use super::{Counted, PLUGIN, behind_a_proxy, bounds};
use crate::component_http::fixtures::Fixture;
use crate::component_http::world::{Digests, FRONT, MIDDLE, TAIL};

#[tokio::test(flavor = "multi_thread")]
async fn opening_a_page_of_an_app_stays_within_its_statements() {
    let counted = Counted::with_the_app().await;
    let path = format!("/apps/{PLUGIN}/one");

    let visit = counted.count(&path, &[], "found").await;

    visit.within(&bounds(&[
        ("grants", 1),
        ("other", 12),
        ("person", 4),
        ("ping", 17),
        ("session", 1),
    ]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_with_many_platform_calls_stays_within_its_statements() {
    let counted = Counted::with_the_app().await;
    counted.seed().await;
    let path = format!("/apps/{PLUGIN}");

    let visit = counted.count(&path, &[], "found").await;

    visit.within(&bounds(&[
        ("grants", 25),
        ("other", 18),
        ("own", 16),
        ("person", 10),
        ("ping", 92),
        ("rules", 4),
        ("schema", 18),
        ("session", 1),
        ("transaction", 2),
    ]));
}

#[tokio::test(flavor = "multi_thread")]
async fn one_plugin_call_stays_within_its_statements() {
    let counted = Counted::with_the_app().await;
    let path = format!("/apps/{PLUGIN}/one");

    let call = counted.call(&path, "component-member").await;

    call.within(&bounds(&[
        ("grants", 1),
        ("other", 7),
        ("person", 2),
        ("ping", 10),
        ("session", 1),
    ]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_from_app_to_app_stays_within_its_statements() {
    let (world, proxy) = behind_a_proxy().await;
    let digests = Digests {
        front: world.install(FRONT, "1.0.0", Fixture::Front).await,
        middle: world.install(MIDDLE, "1.0.0", Fixture::Middle).await,
        tail: world.install(TAIL, "1.0.0", Fixture::Tail).await,
    };
    world.approve_chain(&digests).await;
    let (status, body) = world.activate(&digests).await;
    assert_eq!(status, 302, "{body}");
    let counted = Counted {
        world,
        proxy,
        _shelf: None,
    };
    let path = format!("/plugins/{FRONT}/api/lamp");

    let json = [("accept", "application/json")];
    let chain = counted.count(&path, &json, "front>middle>tail").await;

    chain.within(&bounds(&[
        ("other", 3),
        ("person", 1),
        ("ping", 4),
        ("session", 1),
    ]));
}
