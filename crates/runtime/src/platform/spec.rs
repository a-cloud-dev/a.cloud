use std::{collections::BTreeMap, path::Path};

use wasmtime::component::types::{ComponentFunc, Type};
use wit_parser::{Handle, InterfaceId, Resolve, SourceMap, Type as Wit, TypeDefKind};

use crate::{
    error::{Error, Result},
    shape::{ComponentShape, InterfaceKind, InterfaceShape, Signature},
};

const FAULT_CASES: [(&str, bool); 6] = [
    ("denied", false),
    ("not-found", false),
    ("invalid", true),
    ("conflict", true),
    ("limit", true),
    ("unavailable", false),
];

#[derive(Debug, thiserror::Error)]
#[error("invalid platform WIT: {0}")]
pub struct WitError(String);

#[derive(Clone, Debug, PartialEq)]
enum Spec {
    Bool,
    U8,
    U16,
    U32,
    U64,
    S8,
    S16,
    S32,
    S64,
    F32,
    F64,
    Char,
    String,
    List(Box<Spec>),
    Option(Box<Spec>),
    Result(Option<Box<Spec>>, Option<Box<Spec>>),
    Tuple(Vec<Spec>),
    Record(Vec<(String, Spec)>),
    Variant(Vec<(String, Option<Spec>)>),
    Enum(Vec<String>),
    Flags(Vec<String>),
    Own,
    Borrow,
}

#[derive(Clone, Debug, PartialEq)]
struct Function {
    params: Vec<Spec>,
    result: Spec,
}

#[derive(Clone, Debug)]
pub struct PlatformInterface {
    name: String,
    functions: BTreeMap<String, Function>,
}

impl PlatformInterface {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn function_names(&self) -> impl Iterator<Item = &str> {
        self.functions.keys().map(String::as_str)
    }

    pub fn parse(source: &str) -> std::result::Result<Vec<Self>, WitError> {
        Self::parse_package(&[("platform.wit", source)])
    }

    pub fn parse_package(files: &[(&str, &str)]) -> std::result::Result<Vec<Self>, WitError> {
        let mut sources = SourceMap::new();
        for (name, source) in files {
            sources.push(Path::new(name), *source);
        }
        let mut resolve = Resolve::new();
        let group = sources
            .parse()
            .map_err(|(_, error)| WitError(format!("{error}")))?;
        let package = resolve
            .push_group(group)
            .map_err(|error| WitError(format!("{error:#}")))?;
        resolve.packages[package]
            .interfaces
            .values()
            .filter(|id| !is_exported_by_plugins(&resolve, **id))
            .map(|id| {
                let name = resolve
                    .id_of(*id)
                    .filter(|name| name.contains('@'))
                    .ok_or_else(|| WitError("a versioned interface is required".into()))?;
                let functions = resolve.interfaces[*id]
                    .functions
                    .values()
                    .map(|found| Ok((found.name.clone(), function(&resolve, found)?)))
                    .collect::<std::result::Result<_, WitError>>()?;
                Ok(Self { name, functions })
            })
            .collect()
    }

    pub(super) fn answers_handle(&self, function: &str) -> bool {
        matches!(
            self.functions.get(function).map(|found| &found.result),
            Some(Spec::Result(Some(ok), _)) if **ok == Spec::Own
        )
    }

    fn matches(&self, function: &str, signature: &Signature) -> bool {
        let Some(wanted) = self.functions.get(function) else {
            return false;
        };
        wanted.params.len() == signature.params.len()
            && wanted
                .params
                .iter()
                .zip(&signature.params)
                .all(|(spec, ty)| same(spec, ty))
            && matches!(signature.results.as_slice(), [ty] if same(&wanted.result, ty))
    }
}

fn is_exported_by_plugins(resolve: &Resolve, interface: InterfaceId) -> bool {
    resolve.interfaces[interface]
        .functions
        .values()
        .any(|found| {
            matches!(
                found.result.map(|ty| spec(resolve, ty)),
                Some(Ok(Spec::Result(_, Some(error)))) if *error == Spec::String
            )
        })
}

fn function(
    resolve: &Resolve,
    found: &wit_parser::Function,
) -> std::result::Result<Function, WitError> {
    let params = found
        .params
        .iter()
        .map(|param| spec(resolve, param.ty))
        .collect::<std::result::Result<_, _>>()?;
    let result = found
        .result
        .map(|ty| spec(resolve, ty))
        .transpose()?
        .filter(|result| matches!(result, Spec::Result(_, Some(error)) if is_fault(error)))
        .ok_or_else(|| WitError(format!("{} must return result<_, error>", found.name)))?;
    Ok(Function { params, result })
}

fn is_fault(error: &Spec) -> bool {
    let Spec::Variant(cases) = error else {
        return false;
    };
    let names: Vec<(&str, bool)> = cases
        .iter()
        .map(|(name, payload)| (name.as_str(), payload == &Some(Spec::String)))
        .collect();
    names == FAULT_CASES
}

pub(crate) fn answers_fault(func: &ComponentFunc) -> bool {
    let mut results = func.results();
    let (Some(Type::Result(result)), None) = (results.next(), results.next()) else {
        return false;
    };
    let Some(Type::Variant(error)) = result.err() else {
        return false;
    };
    error.cases().len() == FAULT_CASES.len()
        && error
            .cases()
            .zip(FAULT_CASES)
            .all(|(case, (name, carries_message))| {
                case.name == name && case.ty == carries_message.then_some(Type::String)
            })
}

fn spec(resolve: &Resolve, ty: Wit) -> std::result::Result<Spec, WitError> {
    Ok(match ty {
        Wit::Bool => Spec::Bool,
        Wit::U8 => Spec::U8,
        Wit::U16 => Spec::U16,
        Wit::U32 => Spec::U32,
        Wit::U64 => Spec::U64,
        Wit::S8 => Spec::S8,
        Wit::S16 => Spec::S16,
        Wit::S32 => Spec::S32,
        Wit::S64 => Spec::S64,
        Wit::F32 => Spec::F32,
        Wit::F64 => Spec::F64,
        Wit::Char => Spec::Char,
        Wit::String => Spec::String,
        Wit::ErrorContext => return Err(WitError("error-context cannot cross".into())),
        Wit::Id(id) => defined(resolve, &resolve.types[id].kind)?,
    })
}

fn boxed(resolve: &Resolve, ty: Option<Wit>) -> std::result::Result<Option<Box<Spec>>, WitError> {
    Ok(ty.map(|ty| spec(resolve, ty)).transpose()?.map(Box::new))
}

fn defined(resolve: &Resolve, kind: &TypeDefKind) -> std::result::Result<Spec, WitError> {
    Ok(match kind {
        TypeDefKind::Type(inner) => spec(resolve, *inner)?,
        TypeDefKind::List(inner) => Spec::List(Box::new(spec(resolve, *inner)?)),
        TypeDefKind::Option(inner) => Spec::Option(Box::new(spec(resolve, *inner)?)),
        TypeDefKind::Result(result) => {
            Spec::Result(boxed(resolve, result.ok)?, boxed(resolve, result.err)?)
        }
        TypeDefKind::Tuple(tuple) => Spec::Tuple(
            tuple
                .types
                .iter()
                .map(|ty| spec(resolve, *ty))
                .collect::<std::result::Result<_, _>>()?,
        ),
        TypeDefKind::Record(record) => Spec::Record(
            record
                .fields
                .iter()
                .map(|field| Ok((field.name.clone(), spec(resolve, field.ty)?)))
                .collect::<std::result::Result<_, WitError>>()?,
        ),
        TypeDefKind::Variant(variant) => Spec::Variant(
            variant
                .cases
                .iter()
                .map(|case| {
                    let payload = case.ty.map(|ty| spec(resolve, ty)).transpose()?;
                    Ok((case.name.clone(), payload))
                })
                .collect::<std::result::Result<_, WitError>>()?,
        ),
        TypeDefKind::Enum(found) => {
            Spec::Enum(found.cases.iter().map(|case| case.name.clone()).collect())
        }
        TypeDefKind::Flags(found) => {
            Spec::Flags(found.flags.iter().map(|flag| flag.name.clone()).collect())
        }
        TypeDefKind::Handle(Handle::Own(_)) => Spec::Own,
        TypeDefKind::Handle(Handle::Borrow(_)) => Spec::Borrow,
        other => return Err(WitError(format!("{} cannot cross", other.as_str()))),
    })
}

fn same_optional(spec: Option<&Spec>, ty: Option<Type>) -> bool {
    match (spec, ty) {
        (None, None) => true,
        (Some(spec), Some(ty)) => same(spec, &ty),
        _ => false,
    }
}

fn same(spec: &Spec, ty: &Type) -> bool {
    match (spec, ty) {
        (Spec::Bool, Type::Bool)
        | (Spec::U8, Type::U8)
        | (Spec::U16, Type::U16)
        | (Spec::U32, Type::U32)
        | (Spec::U64, Type::U64)
        | (Spec::S8, Type::S8)
        | (Spec::S16, Type::S16)
        | (Spec::S32, Type::S32)
        | (Spec::S64, Type::S64)
        | (Spec::F32, Type::Float32)
        | (Spec::F64, Type::Float64)
        | (Spec::Char, Type::Char)
        | (Spec::String, Type::String) => true,
        _ => same_compound(spec, ty),
    }
}

fn same_compound(spec: &Spec, ty: &Type) -> bool {
    match (spec, ty) {
        (Spec::List(inner), Type::List(list)) => same(inner, &list.ty()),
        (Spec::Option(inner), Type::Option(option)) => same(inner, &option.ty()),
        (Spec::Result(ok, err), Type::Result(result)) => {
            same_optional(ok.as_deref(), result.ok()) && same_optional(err.as_deref(), result.err())
        }
        (Spec::Tuple(items), Type::Tuple(tuple)) => {
            items.len() == tuple.types().len()
                && items.iter().zip(tuple.types()).all(|(a, b)| same(a, &b))
        }
        (Spec::Record(fields), Type::Record(record)) => {
            fields.len() == record.fields().len()
                && fields
                    .iter()
                    .zip(record.fields())
                    .all(|((name, spec), field)| name == field.name && same(spec, &field.ty))
        }
        (Spec::Variant(cases), Type::Variant(variant)) => {
            cases.len() == variant.cases().len()
                && cases
                    .iter()
                    .zip(variant.cases())
                    .all(|((name, spec), case)| {
                        name == case.name && same_optional(spec.as_ref(), case.ty)
                    })
        }
        (Spec::Enum(names), Type::Enum(found)) => {
            names.iter().map(String::as_str).eq(found.names())
        }
        (Spec::Flags(names), Type::Flags(found)) => {
            names.iter().map(String::as_str).eq(found.names())
        }
        (Spec::Own, Type::Own(_)) | (Spec::Borrow, Type::Borrow(_)) => true,
        _ => false,
    }
}

pub(crate) fn check_imports(shape: &ComponentShape, offered: &[PlatformInterface]) -> Result<()> {
    shape
        .imports
        .iter()
        .filter(|import| import.kind == InterfaceKind::Platform)
        .try_for_each(|import| check_import(import, offered))
}

fn check_import(import: &InterfaceShape, offered: &[PlatformInterface]) -> Result<()> {
    let found = offered
        .iter()
        .find(|interface| interface.name == import.name)
        .ok_or_else(|| {
            Error::Outdated(format!(
                "{}: the platform does not offer this interface",
                import.name
            ))
        })?;
    let differing = import
        .functions
        .iter()
        .find(|(name, signature)| !found.matches(name, signature));
    match differing {
        Some((name, _)) => Err(Error::Outdated(format!(
            "{}#{name}: signature differs from the platform",
            import.name
        ))),
        None => Ok(()),
    }
}
