use anyhow::{Result, ensure};
use bytes::Bytes;
use wasmtime::{Engine, component::Component};

use super::{super::admission::inspect, verify_shape};

const INTERFACE: &str = "vendor:catalog/inventory@2.3.1";

fn compile(engine: &Engine, wat: &str) -> Result<Component> {
    Ok(Component::new(engine, wat::parse_str(wat)?)?)
}

fn consumer(engine: &Engine, items: &str) -> Result<Component> {
    let wat = format!(r#"(component (import "{INTERFACE}" (instance {items})))"#);
    compile(engine, &wat)
}

fn provider(engine: &Engine, name: &str, core: &str, value: &str) -> Result<Component> {
    let wat = format!(
        r#"(component
          (core module $m (func (export "f") (param {core}) (result {core}) local.get 0))
          (core instance $i (instantiate $m))
          (func $f (param "id" {value}) (result {value}) (canon lift (core func $i "f")))
          (instance $api (export "{name}" (func $f)))
          (export "{INTERFACE}" (instance $api)))"#
    );
    compile(engine, &wat)
}

const QUOTE: &str = r#"(export "quote" (func (param "id" u32) (result u32)))"#;

#[test]
fn only_the_exact_compiled_function_types_link() -> Result<()> {
    let engine = Engine::default();
    let wanted = consumer(&engine, QUOTE)?;
    let matching = provider(&engine, "quote", "i32", "u32")?;
    verify_shape(&engine, &matching, &wanted, INTERFACE)?;
    for (name, core, value) in [("quote", "i64", "u64"), ("price", "i32", "u32")] {
        let other = provider(&engine, name, core, value)?;
        ensure!(verify_shape(&engine, &other, &wanted, INTERFACE).is_err());
    }
    for result in ["u64", "string"] {
        let items = format!(r#"(export "quote" (func (param "id" u32) (result {result})))"#);
        let other = consumer(&engine, &items)?;
        ensure!(verify_shape(&engine, &matching, &other, INTERFACE).is_err());
    }
    let older = "vendor:catalog/inventory@2.3.0";
    ensure!(verify_shape(&engine, &matching, &wanted, older).is_err());
    let empty = compile(&engine, "(component)")?;
    ensure!(verify_shape(&engine, &empty, &wanted, INTERFACE).is_err());
    Ok(())
}

#[test]
fn resources_and_providers_with_business_imports_do_not_link() -> Result<()> {
    let engine = Engine::default();
    let handle = consumer(&engine, r#"(export "item" (type (sub resource)))"#)?;
    let owner = compile(
        &engine,
        &format!(
            r#"(component
              (type $item (resource (rep i32)))
              (instance $api (export "item" (type $item)))
              (export "{INTERFACE}" (instance $api)))"#
        ),
    )?;
    ensure!(verify_shape(&engine, &owner, &handle, INTERFACE).is_err());
    let cyclic = compile(
        &engine,
        &format!(
            r#"(component
              (import "vendor:catalog/back@1.0.0" (instance))
              (instance $api)
              (export "{INTERFACE}" (instance $api)))"#
        ),
    )?;
    let nothing = consumer(&engine, "")?;
    ensure!(verify_shape(&engine, &cyclic, &nothing, INTERFACE).is_err());
    Ok(())
}

#[test]
fn admission_refuses_start_code_and_ungranted_imports() -> Result<()> {
    let engine = Engine::default();
    for wat in [
        r#"(component (core module $m (func $f) (start $f)) (core instance (instantiate $m)))"#,
        r#"(component (import "wasi:sockets/tcp@0.2.0" (instance)))"#,
        r#"(component (import "vendor:catalog/other@1.0.0" (instance)))"#,
    ] {
        let bytes = Bytes::from(wat::parse_str(wat)?);
        ensure!(inspect(&engine, &bytes, Some(INTERFACE)).is_err(), "{wat}");
    }
    Ok(())
}
