use acloud_runtime::Error;

use crate::{
    fixtures::{build, interface},
    world::{World, call},
};

fn with_connections(world: &str, core: &str) -> Vec<u8> {
    let wit = format!(
        "package root:fixture;
         package acloud:service@1.0.0 {{ interface connections {{ close: func(connection: u64); }} }}
         package zz:unheard@1.0.0 {{ interface shop {{ run: func(x: u32) -> u32; }} }}
         world fixture {{ {world} }}"
    );
    build(&wit, core)
}

#[tokio::test]
async fn a_plugin_cannot_offer_connections_itself() {
    let forged = with_connections(
        "export acloud:service/connections@1.0.0;",
        r#"(module (memory (export "memory") 1)
             (func (export "acloud:service/connections@1.0.0#close") (param i64)))"#,
    );
    let world = World::default().await;
    let refused = world.prepare("one", &[("shop", &forged)], &[]).await;
    assert!(
        matches!(&refused, Err(Error::Incompatible(reason)) if reason.contains("belongs to the server")),
        "{refused:?}"
    );
}

#[tokio::test]
async fn an_ordinary_call_holds_no_connections() {
    let shop = interface("shop");
    let curious = with_connections(
        &format!("import acloud:service/connections@1.0.0; export {shop};"),
        &format!(
            r#"(module
                 (import "acloud:service/connections@1.0.0" "close" (func $close (param i64)))
                 (memory (export "memory") 1)
                 (func (export "{shop}#run") (param i32) (result i32)
                   i64.const 1 call $close i32.const 7))"#
        ),
    );
    let world = World::default().await;
    world
        .prepare("one", &[("shop", &curious)], &[])
        .await
        .unwrap();
    let refused = world.number(call("one", "shop", "shop", 1)).await;
    assert!(
        matches!(&refused, Err(Error::Trap(reason)) if reason.contains("only the permanent part")),
        "{refused:?}"
    );
}
