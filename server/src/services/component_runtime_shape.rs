use anyhow::{Context, Result, ensure};
use wasmtime::{
    Engine,
    component::{
        Component,
        types::{ComponentItem, Type},
    },
};

pub(crate) fn verify_shape(
    engine: &Engine,
    provider: &Component,
    consumer: &Component,
    interface: &str,
) -> Result<()> {
    let provider_type = provider.component_type();
    let export = provider_type
        .get_export(engine, interface)
        .context("provider does not export the approved exact interface")?;
    let ComponentItem::ComponentInstance(export_type) = export.ty else {
        anyhow::bail!("provider export is not a component interface");
    };
    ensure!(
        export.implements.is_none() && export.external_id.is_none(),
        "business export annotations are not allowed"
    );
    let ct = consumer.component_type();
    let imports: Vec<_> = ct
        .imports(engine)
        .filter(|(name, _)| !name.starts_with("wasi:"))
        .collect();
    ensure!(
        imports.len() == 1 && imports[0].0 == interface,
        "consumer does not import only the approved exact interface"
    );
    let import = ct
        .get_import(engine, interface)
        .context("consumer interface missing")?;
    let ComponentItem::ComponentInstance(import_type) = import.ty else {
        anyhow::bail!("consumer import is not a component interface");
    };
    ensure!(
        import.implements.is_none() && import.external_id.is_none(),
        "business import annotations are not allowed"
    );
    ensure!(
        import_type.exports(engine).len() == export_type.exports(engine).len(),
        "component interface shape mismatch"
    );
    for (name, expected) in import_type.exports(engine) {
        let actual = export_type
            .get_export(engine, name)
            .context("component interface shape mismatch")?;
        ensure!(
            same_item(expected.ty, actual.ty),
            "component interface shape mismatch"
        );
    }
    ensure!(
        provider
            .component_type()
            .imports(engine)
            .all(|(name, _)| name.starts_with("wasi:")),
        "provider imports unapproved business interfaces"
    );
    Ok(())
}

fn same_item(expected: ComponentItem, actual: ComponentItem) -> bool {
    match (expected, actual) {
        (ComponentItem::ComponentFunc(expected), ComponentItem::ComponentFunc(actual)) => {
            !expected.async_()
                && !actual.async_()
                && expected.params().all(|(_, ty)| plain_value(&ty))
                && expected.results().all(|ty| plain_value(&ty))
                && expected.params().eq(actual.params())
                && expected.results().eq(actual.results())
        }
        (ComponentItem::Type(expected), ComponentItem::Type(actual)) => {
            plain_value(&expected) && expected == actual
        }
        _ => false,
    }
}

fn plain_value(ty: &Type) -> bool {
    match ty {
        Type::Bool
        | Type::S8
        | Type::S16
        | Type::S32
        | Type::S64
        | Type::U8
        | Type::U16
        | Type::U32
        | Type::U64
        | Type::Float32
        | Type::Float64
        | Type::Char
        | Type::String
        | Type::Enum(_) => true,
        Type::Record(record) => record.fields().all(|field| plain_value(&field.ty)),
        Type::List(list) => plain_value(&list.ty()),
        Type::Option(option) => plain_value(&option.ty()),
        Type::Result(result) => result
            .ok()
            .iter()
            .chain(result.err().iter())
            .all(plain_value),
        _ => false,
    }
}

#[cfg(test)]
#[path = "component_runtime_shape_tests.rs"]
mod tests;
