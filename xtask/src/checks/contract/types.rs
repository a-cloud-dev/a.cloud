use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::apitypes::{self, RustType};
use crate::sources::paths::GENERATED_TYPES;
use crate::sources::routes_toml::{self, Contract};
use crate::text::line_with;
use std::collections::BTreeSet;

pub fn check(repo: &Repo, contract: &Contract, findings: &mut Findings) -> Result<()> {
    if !repo.dir_exists("crates/api/src") {
        findings.skip("crates/api/src does not exist yet");
        return Ok(());
    }
    let rust = apitypes::rust_types(repo)?;
    check_referenced_types(contract, &rust, findings);
    let Some(text) = repo.read(GENERATED_TYPES)? else {
        findings.add(
            GENERATED_TYPES,
            1,
            "generated TypeScript types are missing",
            "regenerate them with `cargo test -p acloud-api export_bindings`, which writes server/resources/js/types/api.ts, and commit the result.",
        );
        return Ok(());
    };
    compare_types(&rust, &apitypes::ts_types(&text), findings);
    check_numbers(&text, findings);
    Ok(())
}

fn check_numbers(text: &str, findings: &mut Findings) {
    if text.contains("bigint") {
        findings.add(
            GENERATED_TYPES,
            line_with(text, "bigint"),
            "the web reads numbers from JSON, not bigint",
            "give the field #[ts(type = \"number\")] and regenerate the TypeScript types.",
        );
    }
}

fn check_referenced_types(contract: &Contract, rust: &[RustType], findings: &mut Findings) {
    let known: BTreeSet<&str> = rust.iter().map(|t| t.name.as_str()).collect();
    for name in contract
        .shared_types
        .iter()
        .filter(|n| !known.contains(n.as_str()))
    {
        findings.add(
            routes_toml::PATH,
            1,
            format!("[shared_props] names type `{name}`, which crates/api does not define"),
            "define the type in crates/api with #[derive(TS)] first, then regenerate the TypeScript types.",
        );
    }
    for route in &contract.routes {
        for name in route.types.iter().filter(|n| !known.contains(n.as_str())) {
            findings.add(
                routes_toml::PATH,
                route.line,
                format!("{} names type `{name}`, which crates/api does not define", route.key()),
                "define the type in crates/api with #[derive(TS)] first, then regenerate the TypeScript types.",
            );
        }
    }
}

fn compare_types(rust: &[RustType], ts: &[apitypes::TsType], findings: &mut Findings) {
    let regenerate = "give the type #[ts(export, export_to = \"api.ts\")], regenerate with `cargo test -p acloud-api export_bindings` and commit the result; never edit it by hand.";
    for expected in rust {
        let Some(actual) = ts.iter().find(|t| t.name == expected.name) else {
            findings.add(
                &expected.file,
                expected.line,
                format!("type `{}` is missing from {GENERATED_TYPES}", expected.name),
                regenerate,
            );
            continue;
        };
        if let (Some(want), Some(have)) = (&expected.fields, &actual.fields)
            && want != have
        {
            findings.add(
                GENERATED_TYPES,
                actual.line,
                format!(
                    "type `{}` has fields {have:?} but crates/api defines {want:?}",
                    expected.name
                ),
                regenerate,
            );
        }
    }
    for actual in ts.iter().filter(|t| rust.iter().all(|r| r.name != t.name)) {
        findings.add(
            GENERATED_TYPES,
            actual.line,
            format!("type `{}` no longer exists in crates/api", actual.name),
            regenerate,
        );
    }
}
