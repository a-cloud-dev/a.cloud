use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wasmtime::{
    Engine,
    component::types::{ComponentFunc, ComponentInstance, ComponentItem, Type},
};

use crate::error::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterfaceKind {
    Wasi,
    Platform,
    Service,
    Business,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Signature {
    pub params: Vec<Type>,
    pub results: Vec<Type>,
}

#[derive(Clone, Debug)]
pub struct InterfaceShape {
    pub name: String,
    pub kind: InterfaceKind,
    pub(crate) functions: BTreeMap<String, Signature>,
}

impl InterfaceShape {
    pub fn function_names(&self) -> impl Iterator<Item = &str> {
        self.functions.keys().map(String::as_str)
    }

    pub fn signature(&self, function: &str) -> Option<&Signature> {
        self.functions.get(function)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ComponentShape {
    pub imports: Vec<InterfaceShape>,
    pub exports: Vec<InterfaceShape>,
}

impl ComponentShape {
    pub fn import(&self, name: &str) -> Option<&InterfaceShape> {
        self.imports.iter().find(|interface| interface.name == name)
    }

    pub fn export(&self, name: &str) -> Option<&InterfaceShape> {
        self.exports.iter().find(|interface| interface.name == name)
    }
}

pub(crate) fn incompatible(message: impl Into<String>) -> Error {
    Error::Incompatible(message.into())
}

#[derive(Clone, Copy)]
pub(crate) struct Rules {
    pub max_depth: usize,
    pub handles: bool,
}

pub(crate) fn interface(
    engine: &Engine,
    name: &str,
    kind: InterfaceKind,
    instance: &ComponentInstance,
    rules: Rules,
) -> Result<InterfaceShape> {
    let mut functions = BTreeMap::new();
    for (item_name, item) in instance.exports(engine) {
        match item.ty {
            ComponentItem::ComponentFunc(func) => {
                let signature = signature(&func, rules)
                    .ok_or_else(|| refused(name, item_name, "signature is not plain values"))?;
                functions.insert(item_name.to_owned(), signature);
            }
            ComponentItem::Type(ty) if plain(&ty, rules.max_depth) => {}
            ComponentItem::Resource(_) if rules.handles => {}
            _ => return Err(refused(name, item_name, "item cannot cross a boundary")),
        }
    }
    Ok(InterfaceShape {
        name: name.to_owned(),
        kind,
        functions,
    })
}

fn refused(interface: &str, item: &str, reason: &str) -> Error {
    incompatible(format!("{interface}#{item}: {reason}"))
}

fn is_handle(ty: &Type) -> bool {
    matches!(ty, Type::Own(_) | Type::Borrow(_))
}

fn answers(ty: &Type, rules: Rules) -> bool {
    match ty {
        Type::Result(result) if rules.handles && result.ok().as_ref().is_some_and(is_handle) => {
            result
                .err()
                .is_none_or(|error| plain(&error, rules.max_depth))
        }
        other => plain(other, rules.max_depth),
    }
}

fn signature(func: &ComponentFunc, rules: Rules) -> Option<Signature> {
    if func.async_() {
        return None;
    }
    let params: Vec<Type> = func.params().map(|(_, ty)| ty).collect();
    let results: Vec<Type> = func.results().collect();
    let takes = |ty: &Type| (rules.handles && is_handle(ty)) || plain(ty, rules.max_depth);
    (params.iter().all(takes) && results.iter().all(|ty| answers(ty, rules)))
        .then_some(Signature { params, results })
}

pub(crate) fn plain(ty: &Type, depth: usize) -> bool {
    let Some(inner) = depth.checked_sub(1) else {
        return false;
    };
    let nested = |ty: Type| plain(&ty, inner);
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
        | Type::Enum(_)
        | Type::Flags(_) => true,
        Type::List(list) => nested(list.ty()),
        Type::FixedLengthList(list) => nested(list.ty()),
        Type::Map(map) => nested(map.key()) && nested(map.value()),
        Type::Record(record) => record.fields().all(|field| nested(field.ty)),
        Type::Tuple(tuple) => tuple.types().all(nested),
        Type::Variant(variant) => variant.cases().all(|case| case.ty.is_none_or(nested)),
        Type::Option(option) => nested(option.ty()),
        Type::Result(result) => result.ok().into_iter().chain(result.err()).all(nested),
        Type::Own(_) | Type::Borrow(_) | Type::Future(_) | Type::Stream(_) | Type::ErrorContext => {
            false
        }
    }
}
