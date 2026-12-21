use std::path::Path;

use anyhow::{Context, Result, ensure};
use wasmtime::{
    Engine,
    component::{
        Component,
        types::{ComponentItem, Type},
    },
};

const LOOKUP: &str = "suite-fixture:projects/lookup@0.1.0";

#[derive(Clone, Copy)]
enum Side {
    Import,
    Export,
}

#[derive(Debug, Eq, PartialEq)]
enum Mismatch {
    MissingInterface,
    MissingFunction,
    ParameterType,
    ResultType,
}

fn check(component: &Component, engine: &Engine, side: Side) -> std::result::Result<(), Mismatch> {
    let contract = component.component_type();
    let item = match side {
        Side::Import => contract.get_import(engine, LOOKUP),
        Side::Export => contract.get_export(engine, LOOKUP),
    };
    let Some(ComponentItem::ComponentInstance(lookup)) = item.map(|item| item.ty) else {
        return Err(Mismatch::MissingInterface);
    };
    let Some(ComponentItem::ComponentFunc(title)) =
        lookup.get_export(engine, "title").map(|item| item.ty)
    else {
        return Err(Mismatch::MissingFunction);
    };
    if title.async_() || !title.params().eq([("id", Type::U32)]) {
        return Err(Mismatch::ParameterType);
    }
    let results: Vec<_> = title.results().collect();
    if !matches!(results.as_slice(), [Type::Option(option)] if option.ty() == Type::String) {
        return Err(Mismatch::ResultType);
    }
    Ok(())
}

fn inspect(engine: &Engine, path: &Path) -> Result<Component> {
    Component::from_file(engine, path)
        .map_err(|error| anyhow::anyhow!("compile {}: {error:#}", path.display()))
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let provider = args.next().context("missing provider component path")?;
    let consumer = args.next().context("missing consumer component path")?;
    let mismatched = args
        .next()
        .context("missing mismatched provider component path")?;
    let engine = Engine::default();
    check(
        &inspect(&engine, Path::new(&provider))?,
        &engine,
        Side::Export,
    )
    .map_err(|why| anyhow::anyhow!("valid provider did not match compiled WIT: {why:?}"))?;
    check(
        &inspect(&engine, Path::new(&consumer))?,
        &engine,
        Side::Import,
    )
    .map_err(|why| anyhow::anyhow!("valid consumer did not match compiled WIT: {why:?}"))?;
    let wrong = inspect(&engine, Path::new(&mismatched))?;
    let mismatch = check(&wrong, &engine, Side::Export);
    ensure!(
        mismatch == Err(Mismatch::ParameterType),
        "expected the wrong compiled parameter shape to fail admission, got {mismatch:?}"
    );
    println!("compiled WIT imports and exports passed; same-name u64 provider was rejected");
    Ok(())
}
