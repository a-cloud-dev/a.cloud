use std::{collections::BTreeSet, path::PathBuf};

use wit_parser::{Function, Resolve, Type, TypeDefKind, TypeId};

const AS_A_BLOCK: [&str; 8] = [
    "platform/blobs.[method]upload.write",
    "platform/blobs.read",
    "platform/package-files.read",
    "platform/files.picture",
    "platform/secrets.sign",
    "platform/webhook-handler.handle",
    "serve/handler.handle",
    "http/handler.handle",
];

const ONE_VALUE_PER_BYTE: [(&str, &str); 3] = [
    ("platform/http-client.send", "a large body goes as a blob"),
    ("platform/sql.query", "a value of a row or of a parameter"),
    ("platform/sql.execute", "a value of a parameter"),
];

const BOUND_BY_THE_SERVICE_HOST: [&str; 5] = [
    "service/connections.wait",
    "service/connections.send",
    "service/connections.secure",
    "service/connections.step",
    "service/steps.run",
];

fn holds_bytes(resolve: &Resolve, ty: &Type) -> bool {
    let Type::Id(id) = ty else {
        return false;
    };
    defined(resolve, *id)
}

fn defined(resolve: &Resolve, id: TypeId) -> bool {
    let any = |mut types: Vec<&Type>| types.drain(..).any(|one| holds_bytes(resolve, one));
    match &resolve.types[id].kind {
        TypeDefKind::List(Type::U8) => true,
        TypeDefKind::List(of) | TypeDefKind::Option(of) | TypeDefKind::Type(of) => {
            holds_bytes(resolve, of)
        }
        TypeDefKind::Tuple(tuple) => any(tuple.types.iter().collect()),
        TypeDefKind::Record(record) => any(record.fields.iter().map(|one| &one.ty).collect()),
        TypeDefKind::Variant(variant) => any(variant
            .cases
            .iter()
            .filter_map(|one| one.ty.as_ref())
            .collect()),
        TypeDefKind::Result(result) => any(result.ok.iter().chain(&result.err).collect()),
        _ => false,
    }
}

fn carries(resolve: &Resolve, function: &Function) -> bool {
    function
        .params
        .iter()
        .map(|param| &param.ty)
        .chain(function.result.as_ref())
        .any(|ty| holds_bytes(resolve, ty))
}

fn found() -> BTreeSet<String> {
    let crates = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut resolve = Resolve::default();
    let packages = [
        "platform/wit",
        "api/wit/acloud-serve",
        "api/wit/acloud-http",
        "runtime/wit",
    ];
    for package in packages {
        resolve.push_dir(crates.join(package)).expect(package);
    }
    resolve
        .interfaces
        .iter()
        .flat_map(|(_, interface)| {
            let package = interface.package.map(|id| &resolve.packages[id].name.name);
            let name = interface.name.clone().unwrap_or_default();
            let resolve = &resolve;
            interface
                .functions
                .values()
                .filter(move |function| carries(resolve, function))
                .map(move |function| {
                    let package = package.cloned().unwrap_or_default();
                    format!("{package}/{name}.{}", function.name)
                })
        })
        .collect()
}

#[test]
fn every_function_that_carries_bytes_says_how_they_cross() {
    let listed: BTreeSet<String> = AS_A_BLOCK
        .iter()
        .chain(ONE_VALUE_PER_BYTE.iter().map(|(name, _)| name))
        .chain(&BOUND_BY_THE_SERVICE_HOST)
        .map(|name| (*name).to_owned())
        .collect();

    assert_eq!(found(), listed);
}
