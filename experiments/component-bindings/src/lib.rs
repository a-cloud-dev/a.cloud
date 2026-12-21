#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Endpoint<'a> {
    pub tenant: &'a str,
    pub component: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Interface<'a> {
    pub namespace: &'a str,
    pub package: &'a str,
    pub name: &'a str,
    pub version: [u32; 3],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Digest(pub [u8; 32]);

pub struct Component<'a, Shape> {
    pub endpoint: Endpoint<'a>,
    pub verified_digest: Digest,
    pub required_imports: BTreeMap<Interface<'a>, Shape>,
    pub exports: BTreeMap<Interface<'a>, Shape>,
}

pub struct Binding<'a> {
    pub consumer: Endpoint<'a>,
    pub provider: Endpoint<'a>,
    pub interface: Interface<'a>,
    pub expected_provider_digest: Digest,
}

#[derive(Debug, Eq, PartialEq)]
pub enum InvalidBinding {
    DuplicateComponent,
    DuplicateBinding,
    DifferentTenant,
    UnknownConsumer,
    MissingProvider,
    UndeclaredImport,
    DigestMismatch,
    MissingExactExport,
    TypeMismatch,
    UnboundRequiredImport,
    Cycle,
}

type Inventory<'a, Shape> = BTreeMap<Endpoint<'a>, &'a Component<'a, Shape>>;
type Edges<'a> = BTreeMap<Endpoint<'a>, BTreeSet<Endpoint<'a>>>;

fn validate_edge<'a, Shape: Eq>(
    inventory: &Inventory<'a, Shape>,
    binding: &Binding<'a>,
) -> Result<(), InvalidBinding> {
    if binding.consumer.tenant != binding.provider.tenant {
        return Err(InvalidBinding::DifferentTenant);
    }
    let consumer = inventory
        .get(&binding.consumer)
        .ok_or(InvalidBinding::UnknownConsumer)?;
    let provider = inventory
        .get(&binding.provider)
        .ok_or(InvalidBinding::MissingProvider)?;
    let expected_shape = consumer
        .required_imports
        .get(&binding.interface)
        .ok_or(InvalidBinding::UndeclaredImport)?;
    if provider.verified_digest != binding.expected_provider_digest {
        return Err(InvalidBinding::DigestMismatch);
    }
    let exported_shape = provider
        .exports
        .get(&binding.interface)
        .ok_or(InvalidBinding::MissingExactExport)?;
    if expected_shape != exported_shape {
        return Err(InvalidBinding::TypeMismatch);
    }
    Ok(())
}

pub fn validate<'a, Shape: Eq>(
    components: &'a [Component<'a, Shape>],
    bindings: &[Binding<'a>],
) -> Result<(), InvalidBinding> {
    let inventory: Inventory<'a, Shape> = components.iter().map(|c| (c.endpoint, c)).collect();
    if inventory.len() != components.len() {
        return Err(InvalidBinding::DuplicateComponent);
    }
    let mut bound = BTreeSet::new();
    let mut edges = Edges::new();
    for binding in bindings {
        if !bound.insert((binding.consumer, binding.interface)) {
            return Err(InvalidBinding::DuplicateBinding);
        }
        validate_edge(&inventory, binding)?;
        edges
            .entry(binding.consumer)
            .or_default()
            .insert(binding.provider);
    }
    for component in components {
        for interface in component.required_imports.keys() {
            if !bound.contains(&(component.endpoint, *interface)) {
                return Err(InvalidBinding::UnboundRequiredImport);
            }
        }
    }
    check_acyclic(&edges)
}

fn check_acyclic(edges: &Edges<'_>) -> Result<(), InvalidBinding> {
    let mut remaining = BTreeMap::new();
    let mut dependents = Edges::new();
    for (&consumer, providers) in edges {
        remaining.insert(consumer, providers.len());
        for &provider in providers {
            dependents.entry(provider).or_default().insert(consumer);
        }
    }
    let mut ready: Vec<_> = dependents
        .keys()
        .filter(|provider| !remaining.contains_key(*provider))
        .copied()
        .collect();
    while let Some(provider) = ready.pop() {
        for consumer in dependents.get(&provider).into_iter().flatten() {
            if let Some(count) = remaining.get_mut(consumer) {
                *count -= 1;
                if *count == 0 {
                    remaining.remove(consumer);
                    ready.push(*consumer);
                }
            }
        }
    }
    if remaining.is_empty() {
        Ok(())
    } else {
        Err(InvalidBinding::Cycle)
    }
}
