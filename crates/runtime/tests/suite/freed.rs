use acloud_runtime::*;

use crate::{
    fixtures::{self, ALLOCATOR, interface},
    world::{World, call},
};

const LIST: &str = "list<u8>";
const TEXT: &str = "string";
const RESULT: &str = "result<list<u8>, string>";

fn world(reply: &str, direction: &str) -> String {
    format!(
        "package root:fixture; package zz:unheard@1.0.0 {{
           interface back {{ run: func(data: list<u8>) -> {reply}; }}
           interface front {{ run: func(x: u32) -> u32; }} }}
         world fixture {{ {direction} }}"
    )
}

fn provider(reply: &str, case: u32) -> Vec<u8> {
    let back = interface("back");
    let pointer = if reply == RESULT { 12 } else { 8 };
    let core = format!(
        r#"(module {ALLOCATOR}
             (func (export "{back}#run") (param $at i32) (param $length i32) (result i32)
               i32.const 8 i32.const {case} i32.store
               i32.const {pointer} local.get $at i32.store
               i32.const {pointer} local.get $length i32.store offset=4
               i32.const 8)
             (func (export "cabi_post_{back}#run") (param i32)
               i32.const {pointer} i32.load
               i32.const 255
               i32.const {pointer} i32.load offset=4
               memory.fill))"#
    );
    fixtures::build(&world(reply, &format!("export {back};")), &core)
}

fn consumer(reply: &str) -> Vec<u8> {
    let (front, back) = (interface("front"), interface("back"));
    let pointer = if reply == RESULT { 20 } else { 16 };
    let core = format!(
        r#"(module
             (import "{back}" "run" (func $back (param i32 i32 i32)))
             {ALLOCATOR}
             (data (i32.const 64) "abcd")
             (func (export "{front}#run") (param $x i32) (result i32)
               i32.const 64 i32.const 4 i32.const 16 call $back
               i32.const {pointer} i32.load i32.load8_u))"#
    );
    let directions = format!("import {back}; export {front};");
    fixtures::build(&world(reply, &directions), &core)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_gets_what_another_answered_before_that_one_freed_it() {
    for (reply, case) in [(LIST, 0), (TEXT, 0), (RESULT, 0), (RESULT, 1)] {
        let apps = World::new(Limits::default()).await;
        let (front, back) = (consumer(reply), provider(reply, case));
        apps.prepare("g", &[("a", &front), ("b", &back)], &[("a", "back", "b")])
            .await
            .unwrap();

        let got = apps.number(call("g", "a", "front", 0)).await;

        assert_eq!(got, Ok(u32::from(b'a')), "{reply} {case}");
    }
}
