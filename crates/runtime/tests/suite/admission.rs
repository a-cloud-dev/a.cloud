use crate::{
    fixtures::{self, interface},
    world::{World, call},
};
use acloud_runtime::*;

async fn refused(text: &str) -> Error {
    let world = World::default().await;
    let bytes = fixtures::component(text);
    world.prepare("g", &[("a", &bytes)], &[]).await.unwrap_err()
}

#[tokio::test(flavor = "multi_thread")]
async fn incompatible_types_are_refused_before_activation() {
    let world = World::default().await;
    let a = fixtures::relay("front", &["back"]);
    let b = fixtures::echo("back");

    let result = world
        .prepare("g", &[("a", &a), ("b", &b)], &[("a", "back", "b")])
        .await;

    assert!(matches!(result, Err(Error::Incompatible(_))), "{result:?}");
    assert_eq!(world.runtime.stats().generations, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn handles_and_async_functions_are_refused() {
    for text in [
        r#"(component (import "zz:unheard/res@1.0.0"
             (instance (export "thing" (type (sub resource))))))"#,
        r#"(component (import "zz:unheard/s@1.0.0" (instance
             (type $s (stream u8))
             (export "run" (func (param "x" $s))))))"#,
        r#"(component (import "zz:unheard/f@1.0.0" (instance
             (type $f (future u8))
             (export "run" (func (result $f))))))"#,
        r#"(component (import "zz:unheard/a@1.0.0"
             (instance (export "run" (func async)))))"#,
    ] {
        let error = refused(text).await;
        assert!(matches!(error, Error::Incompatible(_)), "{text}: {error:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn ambient_wasi_and_platform_imports_are_refused() {
    let sockets = refused(r#"(component (import "wasi:sockets/network@0.2.0" (instance)))"#).await;
    let platform = refused(
        r#"(component (import "acloud:platform/blobs@1.0.0"
             (instance (export "run" (func)))))"#,
    )
    .await;

    assert!(matches!(sockets, Error::Incompatible(_)), "{sockets:?}");
    assert!(
        matches!(platform, Error::NeedsUpdate { .. }),
        "{platform:?}"
    );
}

#[test]
fn inspection_lists_imports_and_exports_for_the_graph() {
    let bytes = fixtures::relay("front", &["back", "side"]);

    let shape = inspect(&bytes, &Limits::default()).unwrap();

    let names: Vec<_> = shape.imports.iter().map(|i| i.name.clone()).collect();
    assert_eq!(names, [interface("back"), interface("side")]);
    assert_eq!(shape.exports[0].name, interface("front"));
    assert_eq!(shape.exports[0].kind, InterfaceKind::Business);
}

#[test]
fn inspection_refuses_oversized_and_deeply_nested_components() {
    let bytes = fixtures::relay("front", &["back"]);
    let tiny = Limits {
        max_component_bytes: 16,
        ..Limits::default()
    };
    let deep = fixtures::component(
        r#"(component (import "zz:unheard/d@1.0.0" (instance
             (type $a (list u8))
             (type $b (list $a))
             (type $c (list $b))
             (export "run" (func (param "x" $c))))))"#,
    );
    let shallow = Limits {
        max_value_depth: 3,
        ..Limits::default()
    };

    assert!(matches!(
        inspect(&bytes, &tiny),
        Err(Error::Incompatible(_))
    ));
    assert!(matches!(
        inspect(&deep, &shallow),
        Err(Error::Incompatible(_))
    ));
    assert!(inspect(&deep, &Limits::default()).is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn record_types_must_match_across_separately_compiled_components() {
    let world = World::default().await;
    let a = fixtures::point_consumer("x: u32, y: u32");
    let same = fixtures::point_provider("x: u32, y: u32");
    let renamed = fixtures::point_provider("x: u32, z: u32");
    let edges = [("a", "shapes", "b")];

    let refused = world
        .prepare("renamed", &[("a", &a), ("b", &renamed)], &edges)
        .await;
    world
        .prepare("same", &[("a", &a), ("b", &same)], &edges)
        .await
        .unwrap();

    assert!(
        matches!(refused, Err(Error::Incompatible(_))),
        "{refused:?}"
    );
    assert_eq!(world.number(call("same", "a", "front", 4)).await, Ok(8));
}
