use crate::fixtures::{ALLOCATOR, build, interface};

const ITEMS: u32 = 100;
pub const PAYLOAD: u32 = 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Small,
    Records,
    Bytes,
}

impl Shape {
    pub const ALL: [Self; 3] = [Self::Small, Self::Records, Self::Bytes];

    pub fn name(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Records => "records",
            Self::Bytes => "bytes",
        }
    }

    fn types(self) -> &'static str {
        match self {
            Self::Small => "record point { x: u32, y: u32, z: u64 }",
            Self::Records => "record item { id: u32, name: string }",
            Self::Bytes => "",
        }
    }

    fn params(self) -> &'static str {
        match self {
            Self::Small => "p: point",
            Self::Records => "items: list<item>",
            Self::Bytes => "data: list<u8>",
        }
    }

    fn flat(self) -> &'static str {
        match self {
            Self::Small => "i32 i32 i64",
            Self::Records | Self::Bytes => "i32 i32",
        }
    }

    pub fn arguments(self) -> String {
        match self {
            Self::Small => "i32.const 1 i32.const 2 i64.const 3".to_owned(),
            Self::Records => format!("i32.const 1024 i32.const {ITEMS}"),
            Self::Bytes => format!("i32.const 65536 i32.const {PAYLOAD}"),
        }
    }

    pub fn memory(self) -> (u32, String) {
        match self {
            Self::Small => (1, String::new()),
            Self::Records => {
                let table: String = (0..ITEMS)
                    .map(|id| {
                        [id, 8192, 8]
                            .iter()
                            .flat_map(|word| word.to_le_bytes())
                            .map(|byte| format!("\\{byte:02x}"))
                            .collect::<String>()
                    })
                    .collect();
                let data = format!(
                    r#"(data (i32.const 1024) "{table}") (data (i32.const 8192) "abcdefgh")"#
                );
                (1, data)
            }
            Self::Bytes => (17, String::new()),
        }
    }

    fn reply(self) -> &'static str {
        match self {
            Self::Small => "local.get 0 local.get 1 i32.add",
            Self::Records | Self::Bytes => "local.get 1",
        }
    }

    pub fn provider_body(self) -> String {
        let reply = self.reply();
        format!("i32.const 1024 global.set $next {reply}")
    }
}

fn package(shape: Shape, world: &str) -> String {
    let (types, params) = (shape.types(), shape.params());
    format!(
        "package root:fixture; package zz:unheard@1.0.0 {{
           interface shape {{ {types} run: func({params}) -> u32; }}
           interface front {{ run: func(k: u32) -> u32; }} }}
         world fixture {{ {world} }}"
    )
}

pub fn provider(shape: Shape) -> Vec<u8> {
    let exported = interface("shape");
    let (flat, body) = (shape.flat(), shape.provider_body());
    build(
        &package(shape, &format!("export {exported};")),
        &format!(
            r#"(module {ALLOCATOR}
                 (func (export "{exported}#run") (param {flat}) (result i32) {body}))"#
        ),
    )
}

pub fn consumer(shape: Shape) -> Vec<u8> {
    let (imported, exported) = (interface("shape"), interface("front"));
    let (flat, arguments) = (shape.flat(), shape.arguments());
    let (pages, data) = shape.memory();
    build(
        &package(shape, &format!("import {imported}; export {exported};")),
        &format!(
            r#"(module
                 (import "{imported}" "run" (func $next (param {flat}) (result i32)))
                 (memory (export "memory") {pages}) {data}
                 (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32) unreachable)
                 (func (export "{exported}#run") (param $k i32) (result i32)
                   (local $sum i32)
                   (loop $again
                     {arguments} call $next local.get $sum i32.add local.set $sum
                     local.get $k i32.const 1 i32.sub local.tee $k br_if $again)
                   local.get $sum))"#
        ),
    )
}

fn value_type(shape: Shape) -> (&'static str, &'static str, &'static str) {
    match shape {
        Shape::Small => (
            r#"(type $t (record (field "x" u32) (field "y" u32) (field "z" u64)))"#,
            "point",
            "$named",
        ),
        Shape::Records => (
            r#"(type $t (record (field "id" u32) (field "name" string)))"#,
            "item",
            "(list $named)",
        ),
        Shape::Bytes => ("(type $t (list u8))", "data", "$named"),
    }
}

pub fn linked(shape: Shape) -> Vec<u8> {
    let (declared, name, param) = value_type(shape);
    let (flat, body) = (shape.flat(), shape.provider_body());
    let (pages, data) = shape.memory();
    let arguments = shape.arguments();
    crate::fixtures::component(&format!(
        r#"(component
          (component $provider
            {declared} (export $named "{name}" (type $t))
            (core module $m {ALLOCATOR}
              (func (export "run") (param {flat}) (result i32) {body}))
            (core instance $i (instantiate $m))
            (func $run (param "v" {param}) (result u32)
              (canon lift (core func $i "run") (memory (core memory $i "memory"))
                (realloc (core func $i "cabi_realloc"))))
            (export "run" (func $run)))
          (component $consumer
            {declared} (import "{name}" (type $named (eq $t)))
            (import "run" (func $run (param "v" {param}) (result u32)))
            (core module $libc (memory (export "memory") {pages}) {data})
            (core instance $libc (instantiate $libc))
            (core func $lowered (canon lower (func $run) (memory (core memory $libc "memory"))))
            (core module $m
              (import "env" "run" (func $next (param {flat}) (result i32)))
              (func (export "run") (param $k i32) (result i32)
                (local $sum i32)
                (loop $again
                  {arguments} call $next local.get $sum i32.add local.set $sum
                  local.get $k i32.const 1 i32.sub local.tee $k br_if $again)
                local.get $sum))
            (core instance $i (instantiate $m
              (with "env" (instance (export "run" (func $lowered))))))
            (func $front (param "k" u32) (result u32) (canon lift (core func $i "run")))
            (export "run" (func $front)))
          (instance $p (instantiate $provider))
          (instance $c (instantiate $consumer
            (with "{name}" (type $p "{name}")) (with "run" (func $p "run"))))
          (export "run" (func $c "run")))"#
    ))
}
