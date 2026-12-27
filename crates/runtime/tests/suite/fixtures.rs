use std::fmt::Write as _;

const PACKAGE: &str = "zz:unheard";
const VERSION: &str = "1.0.0";

pub fn interface(name: &str) -> String {
    format!("{PACKAGE}/{name}@{VERSION}")
}

pub fn build(wit: &str, core: &str) -> Vec<u8> {
    let mut resolve = wit_parser::Resolve::default();
    let package = resolve.push_str("fixture.wit", wit).unwrap();
    let world = resolve.select_world(&[package], Some("fixture")).unwrap();
    let mut module = wat::parse_str(core).unwrap();
    wit_component::embed_component_metadata(
        &mut module,
        &resolve,
        world,
        wit_component::StringEncoding::UTF8,
    )
    .unwrap();
    wit_component::ComponentEncoder::default()
        .module(&module)
        .unwrap()
        .validate(true)
        .encode()
        .unwrap()
}

fn package(interfaces: &[&str], signature: &str, world: &str) -> String {
    let mut wit = format!("package root:fixture; package {PACKAGE}@{VERSION} {{");
    for name in interfaces {
        write!(wit, " interface {name} {{ run: {signature}; }}").unwrap();
    }
    write!(wit, " }} world fixture {{ {world} }}").unwrap();
    wit
}

const NUMBER: &str = "func(x: u32) -> u32";
const TEXT: &str = "func(x: string) -> string";

pub fn leaf(export: &str, globals: &str, body: &str) -> Vec<u8> {
    let exported = interface(export);
    build(
        &package(&[export], NUMBER, &format!("export {exported};")),
        &format!(
            r#"(module (memory (export "memory") 1) {globals}
                 (func (export "{exported}#run") (param $x i32) (result i32) {body}))"#
        ),
    )
}

pub fn plus(export: &str, amount: u32) -> Vec<u8> {
    leaf(
        export,
        "",
        &format!("local.get $x i32.const {amount} i32.add"),
    )
}

#[cfg(target_os = "linux")]
pub fn costly(export: &str, steps: u32) -> Vec<u8> {
    let steps: String = (0..steps)
        .map(|step| format!("local.get $x i32.const {step} i32.xor i32.mul "))
        .collect();
    leaf(export, "", &format!("local.get $x {steps}"))
}

pub fn counter(export: &str) -> Vec<u8> {
    leaf(
        export,
        "(global $calls (mut i32) (i32.const 0))",
        "global.get $calls i32.const 1 i32.add global.set $calls
         global.get $calls i32.const 1000000 i32.mul local.get $x i32.add",
    )
}

pub fn spin(export: &str) -> Vec<u8> {
    leaf(export, "", "(loop $again br $again) i32.const 0")
}

pub fn burn(export: &str) -> Vec<u8> {
    leaf(
        export,
        "",
        "(local $i i32)
         (loop $again
           local.get $i i32.const 1 i32.add local.tee $i
           local.get $x i32.lt_u br_if $again)
         local.get $i",
    )
}

pub fn grow(export: &str) -> Vec<u8> {
    leaf(
        export,
        "",
        "local.get $x memory.grow i32.const -1 i32.eq if unreachable end local.get $x",
    )
}

pub fn relay(export: &str, calls: &[&str]) -> Vec<u8> {
    let mut imports: Vec<&str> = calls.to_vec();
    imports.sort_unstable();
    imports.dedup();
    let exported = interface(export);
    let mut world = format!("export {exported};");
    let mut declared = String::new();
    for (index, name) in imports.iter().enumerate() {
        let imported = interface(name);
        write!(world, " import {imported};").unwrap();
        write!(
            declared,
            r#"(import "{imported}" "run" (func $i{index} (param i32) (result i32)))"#
        )
        .unwrap();
    }
    let body: String = calls
        .iter()
        .map(|call| {
            let index = imports.iter().position(|name| name == call).unwrap();
            format!(" call $i{index}")
        })
        .collect();
    let names: Vec<&str> = std::iter::once(export).chain(imports).collect();
    build(
        &package(&names, NUMBER, &world),
        &format!(
            r#"(module {declared}
                 (func (export "{exported}#run") (param i32) (result i32)
                   local.get 0 {body} i32.const 1 i32.add))"#
        ),
    )
}

pub const ALLOCATOR: &str = r#"
    (memory (export "memory") 1)
    (global $next (mut i32) (i32.const 1024))
    (func (export "cabi_realloc") (param i32 i32 i32 i32) (result i32)
      (local $at i32)
      global.get $next local.set $at
      global.get $next local.get 3 i32.add i32.const 7 i32.add i32.const -8 i32.and
      global.set $next
      (block $fits
        (loop $more
          global.get $next memory.size i32.const 65536 i32.mul i32.le_u br_if $fits
          i32.const 1 memory.grow i32.const -1 i32.eq if unreachable end
          br $more))
      local.get $at)"#;

pub fn echo(export: &str) -> Vec<u8> {
    let exported = interface(export);
    build(
        &package(&[export], TEXT, &format!("export {exported};")),
        &format!(
            r#"(module {ALLOCATOR}
                 (func (export "{exported}#run") (param i32 i32) (result i32)
                   i32.const 8 local.get 0 i32.store
                   i32.const 12 local.get 1 i32.store
                   i32.const 8))"#
        ),
    )
}

pub fn text_relay(export: &str, import: &str) -> Vec<u8> {
    let (exported, imported) = (interface(export), interface(import));
    let world = format!("export {exported}; import {imported};");
    build(
        &package(&[export, import], TEXT, &world),
        &format!(
            r#"(module (import "{imported}" "run" (func $next (param i32 i32 i32)))
                 {ALLOCATOR}
                 (func (export "{exported}#run") (param i32 i32) (result i32)
                   local.get 0 local.get 1 i32.const 8 call $next
                   i32.const 8))"#
        ),
    )
}

pub fn component(text: &str) -> Vec<u8> {
    wat::parse_str(text).unwrap()
}

pub fn flood(export: &str, length: u32) -> Vec<u8> {
    let exported = interface(export);
    build(
        &package(&[export], TEXT, &format!("export {exported};")),
        &format!(
            r#"(module {ALLOCATOR}
                 (func (export "{exported}#run") (param i32 i32) (result i32)
                   i32.const 8 i32.const 1024 i32.store
                   i32.const 12 i32.const {length} i32.store
                   i32.const 8))"#
        ),
    )
}

fn point_package(fields: &str, world: &str) -> String {
    format!(
        "package root:fixture; package {PACKAGE}@{VERSION} {{
           interface shapes {{ record point {{ {fields} }} run: func(p: point) -> u32; }}
           interface front {{ run: {NUMBER}; }} }}
         world fixture {{ {world} }}"
    )
}

pub fn point_provider(fields: &str) -> Vec<u8> {
    let exported = interface("shapes");
    build(
        &point_package(fields, &format!("export {exported};")),
        &format!(
            r#"(module (memory (export "memory") 1)
                 (func (export "{exported}#run") (param i32 i32) (result i32)
                   local.get 0 local.get 1 i32.add))"#
        ),
    )
}

pub fn point_consumer(fields: &str) -> Vec<u8> {
    let (imported, exported) = (interface("shapes"), interface("front"));
    build(
        &point_package(fields, &format!("import {imported}; export {exported};")),
        &format!(
            r#"(module (import "{imported}" "run" (func $sum (param i32 i32) (result i32)))
                 (memory (export "memory") 1)
                 (func (export "{exported}#run") (param i32) (result i32)
                   local.get 0 local.get 0 call $sum))"#
        ),
    )
}

pub fn environment_count(export: &str) -> Vec<u8> {
    let exported = interface(export);
    let wit = format!(
        "package root:fixture;
         package wasi:cli@0.2.0 {{ interface environment {{
           get-environment: func() -> list<tuple<string, string>>; }} }}
         package {PACKAGE}@{VERSION} {{ interface {export} {{ run: {NUMBER}; }} }}
         world fixture {{ import wasi:cli/environment@0.2.0; export {exported}; }}"
    );
    build(
        &wit,
        &format!(
            r#"(module
                 (import "wasi:cli/environment@0.2.0" "get-environment" (func $env (param i32)))
                 {ALLOCATOR}
                 (func (export "{exported}#run") (param i32) (result i32)
                   i32.const 16 call $env i32.const 20 i32.load local.get 0 i32.add))"#
        ),
    )
}

fn typed_package(world: &str) -> String {
    format!(
        "package root:fixture; package {PACKAGE}@{VERSION} {{
           interface types {{ record point {{ x: u32, y: u32 }} }}
           interface shapes {{ use types.{{point}}; run: func(p: point) -> u32; }}
           interface front {{ run: {NUMBER}; }} }}
         world fixture {{ {world} }}"
    )
}

pub fn typed_provider() -> Vec<u8> {
    let exported = interface("shapes");
    build(
        &typed_package(&format!("export {exported};")),
        &format!(
            r#"(module (memory (export "memory") 1)
                 (func (export "{exported}#run") (param i32 i32) (result i32)
                   local.get 0 local.get 1 i32.add))"#
        ),
    )
}

pub fn typed_consumer() -> Vec<u8> {
    let (imported, exported) = (interface("shapes"), interface("front"));
    build(
        &typed_package(&format!("import {imported}; export {exported};")),
        &format!(
            r#"(module (import "{imported}" "run" (func $sum (param i32 i32) (result i32)))
                 (memory (export "memory") 1)
                 (func (export "{exported}#run") (param i32) (result i32)
                   local.get 0 local.get 0 call $sum))"#
        ),
    )
}

pub fn grow_then_relay(export: &str, import: &str, pages: u32) -> Vec<u8> {
    let (exported, imported) = (interface(export), interface(import));
    let world = format!("export {exported}; import {imported};");
    build(
        &package(&[export, import], NUMBER, &world),
        &format!(
            r#"(module (import "{imported}" "run" (func $next (param i32) (result i32)))
                 (memory (export "memory") 1)
                 (func (export "{exported}#run") (param i32) (result i32)
                   i32.const {pages} memory.grow i32.const -1 i32.eq if unreachable end
                   local.get 0 call $next))"#
        ),
    )
}

pub fn fill_then_relay(export: &str, import: &str, pages: u32) -> Vec<u8> {
    let (exported, imported) = (interface(export), interface(import));
    let world = format!("export {exported}; import {imported};");
    let bytes = pages * 64 * 1024;
    build(
        &package(&[export, import], NUMBER, &world),
        &format!(
            r#"(module (import "{imported}" "run" (func $next (param i32) (result i32)))
                 (memory (export "memory") 1)
                 (func (export "{exported}#run") (param i32) (result i32)
                   i32.const {pages} memory.grow i32.const -1 i32.eq if unreachable end
                   i32.const 65536 i32.const 1 i32.const {bytes} memory.fill
                   local.get 0 call $next))"#
        ),
    )
}
