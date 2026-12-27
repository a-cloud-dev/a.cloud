use wasmtime::component::Val;

use crate::{
    error::{Error, Resource, Result},
    limits::Limits,
};

const CONTAINER_BYTES: usize = 8;

pub(crate) fn check(values: &[Val], limits: &Limits) -> Result<usize> {
    check_with(values, 0, limits)
}

pub(crate) fn check_block(values: &[Val], block: Option<&[u8]>, limits: &Limits) -> Result<usize> {
    let beside = block.map_or(0, |block| CONTAINER_BYTES.saturating_add(block.len()));
    check_with(values, beside, limits)
}

pub(crate) fn check_with(values: &[Val], beside: usize, limits: &Limits) -> Result<usize> {
    let mut budget = limits.max_value_bytes;
    spend(&mut budget, beside)?;
    values
        .iter()
        .try_for_each(|value| measure(value, limits.max_value_depth, &mut budget))?;
    Ok(limits.max_value_bytes - budget)
}

fn spend(budget: &mut usize, bytes: usize) -> Result<()> {
    *budget = budget
        .checked_sub(bytes)
        .ok_or(Error::Budget(Resource::ValueSize))?;
    Ok(())
}

fn each<'a>(
    items: impl IntoIterator<Item = &'a Val>,
    depth: usize,
    budget: &mut usize,
) -> Result<()> {
    items
        .into_iter()
        .try_for_each(|item| measure(item, depth, budget))
}

fn measure(value: &Val, depth: usize, budget: &mut usize) -> Result<()> {
    let inner = depth
        .checked_sub(1)
        .ok_or(Error::Budget(Resource::ValueSize))?;
    spend(budget, scalar_bytes(value))?;
    match value {
        Val::String(text) => spend(budget, text.len()),
        Val::Enum(name) => spend(budget, name.len()),
        Val::List(items) | Val::Tuple(items) | Val::FixedLengthList(items) => {
            each(items, inner, budget)
        }
        Val::Record(fields) => fields.iter().try_for_each(|(name, item)| {
            spend(budget, name.len())?;
            measure(item, inner, budget)
        }),
        Val::Flags(names) => names.iter().try_for_each(|name| spend(budget, name.len())),
        Val::Variant(name, item) => {
            spend(budget, name.len())?;
            each(item.as_deref(), inner, budget)
        }
        Val::Option(item) => each(item.as_deref(), inner, budget),
        Val::Result(item) => {
            let (Ok(item) | Err(item)) = item;
            each(item.as_deref(), inner, budget)
        }
        Val::Map(entries) => entries.iter().try_for_each(|(key, item)| {
            measure(key, inner, budget)?;
            measure(item, inner, budget)
        }),
        Val::Resource(_) | Val::Future(_) | Val::Stream(_) | Val::ErrorContext(_) => Err(
            Error::Incompatible("handles cannot cross a plugin boundary".into()),
        ),
        Val::Bool(_)
        | Val::S8(_)
        | Val::U8(_)
        | Val::S16(_)
        | Val::U16(_)
        | Val::S32(_)
        | Val::U32(_)
        | Val::S64(_)
        | Val::U64(_)
        | Val::Float32(_)
        | Val::Float64(_)
        | Val::Char(_) => Ok(()),
    }
}

fn scalar_bytes(value: &Val) -> usize {
    match value {
        Val::Bool(_) | Val::S8(_) | Val::U8(_) => 1,
        Val::S16(_) | Val::U16(_) => 2,
        Val::S32(_) | Val::U32(_) | Val::Float32(_) | Val::Char(_) => 4,
        _ => 8,
    }
}
