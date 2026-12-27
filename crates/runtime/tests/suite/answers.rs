use acloud_runtime::*;
use tokio_util::sync::CancellationToken;

use crate::{
    fixtures::{self, ALLOCATOR, interface},
    world::{World, budget, call},
};

const SPOIL: &str = "i32.const 255";

const SERVE: &str = "interface serve {
    record header { name: string, value: string }
    record blob { id: string, name: string, media-type: string, size: u64 }
    variant content { text(string), bytes(list<u8>), blob(blob) }
    record request {
        method: string, path: string, query: string, headers: list<header>, body: content,
    }
    variant answer-body { text(string), bytes(list<u8>), blob(string) }
    record response { status: u16, headers: list<header>, body: answer-body }
    run: func(request: request) -> response;
}";

fn echoing() -> Vec<u8> {
    let serve = interface("serve");
    let wit = format!(
        "package root:fixture; package zz:unheard@1.0.0 {{ {SERVE} }}
         world fixture {{ export {serve}; }}"
    );
    let core = format!(
        r#"(module {ALLOCATOR}
             (func (export "{serve}#run")
               (param i32 i32 i32 i32 i32 i32 i32 i32 i32)
               (param $at i32) (param $length i32)
               (param i32 i32 i32 i32 i64) (result i32)
               i32.const 0 i32.const 200 i32.store16
               i32.const 4 i32.const 0 i32.store
               i32.const 8 i32.const 0 i32.store
               i32.const 12 i32.const 1 i32.store8
               i32.const 16 local.get $at i32.store
               i32.const 20 local.get $length i32.store
               i32.const 0)
             (func (export "cabi_post_{serve}#run") (param i32)
               i32.const 16 i32.load {SPOIL} i32.const 20 i32.load memory.fill))"#
    );
    fixtures::build(&wit, &core)
}

fn request() -> Val {
    let empty = || Val::String(String::new());
    let case = Val::Variant("bytes".into(), Some(Box::new(Val::List(Vec::new()))));
    let fields = [
        ("method", empty()),
        ("path", empty()),
        ("query", empty()),
        ("headers", Val::List(Vec::new())),
        ("body", case),
    ];
    Val::Record(fields.map(|(name, value)| (name.to_owned(), value)).into())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_handler_answers_with_the_bytes_it_had_before_it_freed_them() {
    let world = World::new(Limits::default()).await;
    world.prepare("g", &[("a", &echoing())], &[]).await.unwrap();
    let given: Vec<u8> = (0..1000_u32).map(|at| (at % 251) as u8).collect();
    let mut asked = call("g", "a", "serve", 0);
    asked.args = vec![request()];

    let reply = world
        .runtime
        .invoke_carrying(
            asked,
            Some(given.clone()),
            budget(),
            CancellationToken::new(),
            None,
        )
        .await
        .unwrap();

    assert_eq!(reply.block, Some(given));
}
