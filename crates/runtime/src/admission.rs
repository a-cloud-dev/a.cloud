use wasmparser::{Parser, Payload};
use wasmtime::{
    Engine,
    component::{Component, types::ComponentItem},
};

use crate::{
    error::Result,
    service::{PART, STEPS},
    shape::{self, ComponentShape, InterfaceKind, InterfaceShape, Rules, incompatible},
};

pub(crate) const PLATFORM_PREFIX: &str = "acloud:platform/";
pub(crate) const SERVICE_PREFIX: &str = "acloud:service/";
pub(crate) const RESERVED_PREFIX: &str = "acloud:broker/";

const ALLOWED_WASI: &[&str] = &[
    "wasi:cli/environment",
    "wasi:cli/exit",
    "wasi:cli/stdin",
    "wasi:cli/stdout",
    "wasi:cli/stderr",
    "wasi:cli/terminal-input",
    "wasi:cli/terminal-output",
    "wasi:cli/terminal-stdin",
    "wasi:cli/terminal-stdout",
    "wasi:cli/terminal-stderr",
    "wasi:clocks/monotonic-clock",
    "wasi:clocks/wall-clock",
    "wasi:io/error",
    "wasi:io/poll",
    "wasi:io/streams",
    "wasi:http/types",
    "wasi:random/random",
    "wasi:random/insecure",
    "wasi:random/insecure-seed",
    "wasi:filesystem/types",
    "wasi:filesystem/preopens",
];

pub(crate) fn scan(bytes: &[u8], max_bytes: usize) -> Result<Vec<String>> {
    if bytes.len() > max_bytes {
        return Err(incompatible("component exceeds the byte limit"));
    }
    let mut depth = 0usize;
    let mut imports = Vec::new();
    for payload in Parser::new(0).parse_all(bytes) {
        match payload.map_err(|error| incompatible(error.to_string()))? {
            Payload::StartSection { .. } | Payload::ComponentStartSection { .. } => {
                return Err(incompatible("component initialization code is not allowed"));
            }
            Payload::ModuleSection { .. } | Payload::ComponentSection { .. } => depth += 1,
            Payload::End(_) => depth = depth.saturating_sub(1),
            Payload::ComponentImportSection(section) if depth == 0 => {
                for import in section {
                    let import = import.map_err(|error| incompatible(error.to_string()))?;
                    imports.push(import.name.name.to_owned());
                }
            }
            _ => {}
        }
    }
    Ok(imports)
}

pub(crate) fn kind(name: &str) -> InterfaceKind {
    if name.starts_with("wasi:") {
        InterfaceKind::Wasi
    } else if name.starts_with(PLATFORM_PREFIX) {
        InterfaceKind::Platform
    } else if name.starts_with(SERVICE_PREFIX) {
        InterfaceKind::Service
    } else {
        InterfaceKind::Business
    }
}

fn allowed_wasi(name: &str) -> bool {
    name.split_once('@').is_some_and(|(interface, version)| {
        ALLOWED_WASI.contains(&interface)
            && version
                .strip_prefix("0.2.")
                .is_some_and(|patch| !patch.is_empty() && patch.bytes().all(|b| b.is_ascii_digit()))
    })
}

fn versioned_interface(name: &str) -> bool {
    !name.starts_with(RESERVED_PREFIX)
        && name.split_once('@').is_some_and(|(path, version)| {
            !version.is_empty()
                && path.split_once('/').is_some_and(|(package, interface)| {
                    !interface.is_empty() && package.split(':').count() == 2
                })
        })
}

pub(crate) fn inspect(
    engine: &Engine,
    component: &Component,
    max_depth: usize,
) -> Result<ComponentShape> {
    let ty = component.component_type();
    let mut shape = ComponentShape::default();
    for (name, item) in ty.imports(engine) {
        if item.implements.is_some() || item.external_id.is_some() {
            return Err(incompatible(format!(
                "{name}: import aliases are not allowed"
            )));
        }
        if let Some(found) = import(engine, name, item.ty, max_depth)? {
            shape.imports.push(found);
        }
    }
    for (name, item) in ty.exports(engine) {
        if let Some(found) = export(engine, name, item.ty, max_depth)? {
            shape.exports.push(found);
        }
    }
    Ok(shape)
}

fn opaque(name: &str, kind: InterfaceKind) -> InterfaceShape {
    InterfaceShape {
        name: name.to_owned(),
        kind,
        functions: Default::default(),
    }
}

fn import(
    engine: &Engine,
    name: &str,
    item: ComponentItem,
    max_depth: usize,
) -> Result<Option<InterfaceShape>> {
    let kind = kind(name);
    if kind == InterfaceKind::Wasi {
        return if allowed_wasi(name) {
            Ok(Some(opaque(name, kind)))
        } else {
            Err(incompatible(format!("{name}: WASI import is not allowed")))
        };
    }
    match item {
        ComponentItem::ComponentInstance(instance) if versioned_interface(name) => {
            let rules = Rules {
                max_depth,
                handles: kind == InterfaceKind::Platform,
            };
            shape::interface(engine, name, kind, &instance, rules).map(Some)
        }
        ComponentItem::Type(ty) if shape::plain(&ty, max_depth) => Ok(None),
        _ => Err(incompatible(format!(
            "{name}: only versioned interfaces can be imported"
        ))),
    }
}

fn export(
    engine: &Engine,
    name: &str,
    item: ComponentItem,
    max_depth: usize,
) -> Result<Option<InterfaceShape>> {
    let kind = kind(name);
    match item {
        ComponentItem::ComponentInstance(_) if kind == InterfaceKind::Wasi => {
            Ok(Some(opaque(name, kind)))
        }
        ComponentItem::ComponentInstance(_)
            if kind == InterfaceKind::Service && ![PART, STEPS].contains(&name) =>
        {
            Err(incompatible(format!(
                "{name}: this interface belongs to the server"
            )))
        }
        ComponentItem::ComponentInstance(instance) => {
            let rules = Rules {
                max_depth,
                handles: false,
            };
            shape::interface(engine, name, kind, &instance, rules).map(Some)
        }
        ComponentItem::Resource(_) => Err(incompatible(format!(
            "{name}: resources cannot cross a boundary"
        ))),
        _ => Ok(None),
    }
}
