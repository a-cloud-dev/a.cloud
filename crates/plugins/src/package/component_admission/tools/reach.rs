use std::collections::HashMap;

use serde_json::Value;

const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";
const UNFOLLOWABLE: [&str; 7] = [
    "$id",
    "$anchor",
    "$dynamicRef",
    "$dynamicAnchor",
    "$recursiveRef",
    "unevaluatedItems",
    "unevaluatedProperties",
];
const MAX_CHAIN: usize = 64;
const MAX_EXPANSION: usize = 10_000;
const MAX_WORK: usize = 200_000;

#[derive(Clone, Copy)]
enum Step<'a> {
    Same,
    Property(&'a str),
    Items,
    Others(Option<&'a Value>),
}

fn referred<'a>(root: &'a Value, node: &Value) -> Option<&'a Value> {
    let pointer = node.get("$ref")?.as_str()?.strip_prefix('#')?;
    root.pointer(pointer)
}

fn parts<'a>(root: &'a Value, node: &'a Value) -> Vec<(Step<'a>, &'a Value)> {
    let Some(fields) = node.as_object() else {
        return Vec::new();
    };
    let mut found: Vec<(Step, &Value)> = referred(root, node)
        .map(|target| (Step::Same, target))
        .into_iter()
        .collect();
    let named = fields.get("properties");
    for (key, inner) in fields {
        let many = || inner.as_array().into_iter().flatten();
        let map = || inner.as_object().into_iter().flatten();
        match key.as_str() {
            "allOf" | "anyOf" | "oneOf" => found.extend(many().map(|one| (Step::Same, one))),
            "not" | "if" | "then" | "else" => found.push((Step::Same, inner)),
            "dependentSchemas" | "dependencies" => {
                found.extend(map().map(|(_, one)| (Step::Same, one)));
            }
            "properties" => found.extend(map().map(|(name, one)| (Step::Property(name), one))),
            "prefixItems" => found.extend(many().map(|one| (Step::Items, one))),
            "items" | "contains" | "additionalItems" => found.push((Step::Items, inner)),
            "patternProperties" => found.extend(map().map(|(_, one)| (Step::Others(None), one))),
            "additionalProperties" => found.push((Step::Others(named), inner)),
            "propertyNames" => found.push((Step::Others(None), inner)),
            _ => {}
        }
    }
    found
}

fn is_followable(root: &Value, node: &Value) -> bool {
    let Some(fields) = node.as_object() else {
        return true;
    };
    let is_local = |to: &Value| {
        let text = to.as_str().unwrap_or_default();
        (text == "#" || text.starts_with("#/")) && !text.contains('%')
    };
    fields
        .get("$ref")
        .is_none_or(|to| is_local(to) && referred(root, node).is_some())
        && fields.get("$schema").is_none_or(|named| named == DIALECT)
        && UNFOLLOWABLE.iter().all(|key| !fields.contains_key(*key))
}

struct Survey<'a> {
    root: &'a Value,
    chains: HashMap<*const Value, Option<usize>>,
    sizes: HashMap<*const Value, usize>,
}

impl<'a> Survey<'a> {
    fn chain(&mut self, node: &'a Value, above: usize) -> Result<usize, &'static str> {
        if above > MAX_CHAIN {
            return Err("chains too many schemas for one value");
        }
        match self.chains.get(&std::ptr::from_ref(node)) {
            Some(Some(known)) => return Ok(*known),
            Some(None) => return Err("refers to itself for the same value"),
            None => {}
        }
        self.chains.insert(node, None);
        let mut longest = 0;
        for (step, part) in parts(self.root, node) {
            if matches!(step, Step::Same) {
                longest = longest.max(self.chain(part, above + 1)?);
            }
        }
        if longest >= MAX_CHAIN {
            return Err("chains too many schemas for one value");
        }
        self.chains.insert(node, Some(longest + 1));
        Ok(longest + 1)
    }

    fn size(&mut self, node: &'a Value) -> Result<usize, &'static str> {
        if let Some(known) = self.sizes.get(&std::ptr::from_ref(node)) {
            return Ok(*known);
        }
        if !is_followable(self.root, node) {
            return Err("uses a reference or keyword that is not supported");
        }
        self.sizes.insert(node, 1);
        let mut size = 1_usize;
        for (_, part) in parts(self.root, node) {
            size = size.saturating_add(self.size(part)?);
        }
        if size > MAX_EXPANSION {
            return Err("grows too large when its references are followed");
        }
        self.sizes.insert(node, size);
        self.chain(node, 0)?;
        Ok(size)
    }
}

pub(super) fn require_bounded(schema: &Value) -> Result<(), &'static str> {
    let mut survey = Survey {
        root: schema,
        chains: HashMap::new(),
        sizes: HashMap::new(),
    };
    survey.size(schema).map(drop)
}

fn spend<'a>(root: &'a Value, node: &'a Value, value: &Value, left: &mut usize) -> bool {
    let Some(rest) = left.checked_sub(1) else {
        return false;
    };
    *left = rest;
    parts(root, node)
        .into_iter()
        .all(|(step, part)| match step {
            Step::Same => spend(root, part, value, left),
            Step::Property(name) => value
                .get(name)
                .is_none_or(|inner| spend(root, part, inner, left)),
            Step::Items => value
                .as_array()
                .into_iter()
                .flatten()
                .all(|inner| spend(root, part, inner, left)),
            Step::Others(named) => value
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(key, _)| named.is_none_or(|named| named.get(key.as_str()).is_none()))
                .all(|(_, inner)| spend(root, part, inner, left)),
        })
}

pub(super) fn is_cheap_to_check(schema: &Value, value: &Value) -> bool {
    let mut left = MAX_WORK;
    spend(schema, schema, value, &mut left)
}
