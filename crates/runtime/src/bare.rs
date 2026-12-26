use wasmparser::BinaryReader;
use wasmtime::{Engine, Module};

use crate::{error::Result, shape::incompatible};

const HEADER_BYTES: usize = 8;
const COMPONENT_MARK: [u8; 4] = [0x0d, 0, 1, 0];
const CORE_MODULE: u8 = 1;
const NESTED_COMPONENT: u8 = 4;
const CODE: u8 = 10;
const ONLY_A_TRAP: [u8; 4] = [3, 0, 0x00, 0x0b];
const MAX_NESTING: usize = 32;

pub(crate) fn without_code(engine: &Engine, component: &[u8]) -> Result<Vec<u8>> {
    nested(engine, component, MAX_NESTING)
}

fn nested(engine: &Engine, component: &[u8], depth: usize) -> Result<Vec<u8>> {
    let Some(inner) = depth.checked_sub(1) else {
        return Err(incompatible("components are nested too deeply"));
    };
    if component.get(4..HEADER_BYTES) != Some(&COMPONENT_MARK) {
        return Err(incompatible("this is not a component"));
    }
    rewritten(component, |section, content| match section {
        CORE_MODULE => {
            Module::validate(engine, content)
                .map_err(|error| incompatible(format!("{error:#}")))?;
            rewritten(content, |section, content| match section {
                CODE => only_traps(content).map(Some),
                _ => Ok(None),
            })
            .map(Some)
        }
        NESTED_COMPONENT => nested(engine, content, inner).map(Some),
        _ => Ok(None),
    })
}

fn rewritten(
    binary: &[u8],
    replace: impl Fn(u8, &[u8]) -> Result<Option<Vec<u8>>>,
) -> Result<Vec<u8>> {
    let mut reader = BinaryReader::new(binary, 0);
    let mut copy = reader.read_bytes(HEADER_BYTES).map_err(broken)?.to_vec();
    while !reader.eof() {
        let section = reader.read_u8().map_err(broken)?;
        let size = reader.read_var_u32().map_err(broken)?;
        let content = reader.read_bytes(size as usize).map_err(broken)?;
        let replaced = replace(section, content)?;
        let content = replaced.as_deref().unwrap_or(content);
        copy.push(section);
        copy.extend(number(content.len())?);
        copy.extend_from_slice(content);
    }
    Ok(copy)
}

fn only_traps(code: &[u8]) -> Result<Vec<u8>> {
    let functions = BinaryReader::new(code, 0).read_var_u32().map_err(broken)? as usize;
    Ok([number(functions)?, ONLY_A_TRAP.repeat(functions)].concat())
}

fn number(value: usize) -> Result<Vec<u8>> {
    let mut rest = u32::try_from(value).map_err(|error| incompatible(error.to_string()))?;
    let mut bytes = Vec::with_capacity(5);
    while rest >= 0x80 {
        bytes.push(rest.to_le_bytes()[0] | 0x80);
        rest >>= 7;
    }
    bytes.push(rest.to_le_bytes()[0]);
    Ok(bytes)
}

fn broken(error: wasmparser::BinaryReaderError) -> crate::Error {
    incompatible(error.to_string())
}

#[cfg(test)]
mod tests {
    use wasmparser::{Parser, Payload};
    use wasmtime::component::Component;

    use super::*;
    use crate::{Description, Limits, admission, inspect::inspect};

    const WITH_CODE: &str = r#"(component
        (component $inside
            (core module $m
                (memory (export "memory") 1)
                (func (export "add") (param i32 i32) (result i32)
                    (i32.add (local.get 0) (local.get 1))))
            (core instance $i (instantiate $m))
            (func $add (param "a" u32) (param "b" u32) (result u32)
                (canon lift (core func $i "add")))
            (export "add" (func $add)))
        (core module $big
            (func (result i64) (local i64 i64) (i64.mul (local.get 0) (i64.const 3)))
            (func (unreachable)))
        (import "zz:unheard/side@1.0.0" (instance (export "run" (func (param "x" (list string))))))
        (instance $inner (instantiate $inside))
        (instance $out (export "add" (func $inner "add")))
        (export "zz:unheard/front@1.0.0" (instance $out)))"#;

    fn bodies(binary: &[u8]) -> Vec<usize> {
        Parser::new(0)
            .parse_all(binary)
            .filter_map(|payload| match payload.unwrap() {
                Payload::CodeSectionEntry(body) => Some(body.range().len()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_copy_keeps_every_function_but_none_of_its_code() {
        let engine = Engine::default();
        let component = wat::parse_str(WITH_CODE).unwrap();

        let copy = without_code(&engine, &component).unwrap();

        assert_eq!(bodies(&component).len(), 3);
        assert_eq!(bodies(&copy), [3, 3, 3]);
    }

    #[test]
    fn the_inspection_finds_what_a_full_translation_finds() {
        let engine = Engine::default();
        let limits = Limits::default();
        let bytes = wat::parse_str(WITH_CODE).unwrap();
        let translated = Component::new(&engine, &bytes).unwrap();
        let full = admission::inspect(&engine, &translated, limits.max_value_depth).unwrap();

        let found = inspect(&bytes, &limits).unwrap();

        assert_eq!(Description::from(&found), Description::from(&full));
        assert_eq!(found.imports[0].name, "zz:unheard/side@1.0.0");
        assert_eq!(
            found.exports[0].function_names().collect::<Vec<_>>(),
            ["add"]
        );
    }

    #[test]
    fn code_that_is_not_translated_must_still_be_valid() {
        let limits = Limits::default();
        let wrong = "(core module (func (result i32) (i64.const 1)))";
        for text in [
            format!("(component {wrong})"),
            format!("(component (component {wrong}))"),
        ] {
            let bytes = wat::parse_str(&text).unwrap();
            assert!(Component::new(&Engine::default(), &bytes).is_err());
            assert!(inspect(&bytes, &limits).is_err(), "{text}");
        }
    }

    #[test]
    fn a_module_that_only_claims_many_functions_is_refused_before_any_is_written() {
        let claimed = [0xff, 0xff, 0xff, 0xff, 0x0f];
        let module = [b"\0asm\x01\0\0\0".as_slice(), &[CODE, 5], &claimed].concat();
        let component = [
            b"\0asm".as_slice(),
            &COMPONENT_MARK,
            &[CORE_MODULE, 15],
            &module,
        ]
        .concat();

        let refused = without_code(&Engine::default(), &component);

        assert!(refused.is_err());
    }

    #[test]
    fn a_component_that_is_cut_off_or_nested_without_end_is_refused() {
        let limits = Limits::default();
        let whole = wat::parse_str(WITH_CODE).unwrap();
        for length in [0, 7, 8 + 1, whole.len() / 2, whole.len() - 1] {
            assert!(inspect(&whole[..length], &limits).is_err(), "{length}");
        }
        let (open, close) = ("(component ".repeat(40), ")".repeat(40));
        let deep = wat::parse_str(format!("{open}{close}")).unwrap();
        assert!(inspect(&deep, &limits).is_err());
    }
}
