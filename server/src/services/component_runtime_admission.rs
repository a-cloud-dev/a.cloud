use anyhow::{Result, ensure};
use bytes::Bytes;
use wash_runtime::types::{Component, LocalResources};

const MAX_COMPONENT_BYTES: usize = 8 * 1024 * 1024;

pub(super) fn part(name: &str, bytes: Bytes) -> Component {
    Component {
        name: name.into(),
        bytes,
        local_resources: LocalResources {
            memory_limit_mb: 64,
            ..Default::default()
        },
        max_concurrency: 1,
        max_invocations: 1,
        pool_size: 0,
        ..Default::default()
    }
}

pub(super) fn inspect(
    engine: &wasmtime::Engine,
    bytes: &Bytes,
    edge: Option<&str>,
) -> Result<wasmtime::component::Component> {
    ensure!(
        bytes.len() <= MAX_COMPONENT_BYTES,
        "component exceeds byte limit"
    );
    for payload in wasmparser::Parser::new(0).parse_all(bytes) {
        ensure!(
            !matches!(
                payload?,
                wasmparser::Payload::StartSection { .. }
                    | wasmparser::Payload::ComponentStartSection { .. }
            ),
            "component initialization code is not allowed"
        );
    }
    let component = wasmtime::component::Component::new(engine, bytes)?;
    for (name, imported) in component.component_type().imports(engine) {
        ensure!(
            imported.implements.is_none() && imported.external_id.is_none(),
            "import aliases are not allowed"
        );
        ensure!(
            Some(name) == edge || allowed_standard_import(name),
            "unsupported component import: {name}"
        );
    }
    Ok(component)
}

pub(super) fn standard_name(name: &str) -> Option<&str> {
    let (interface, version) = name.split_once('@')?;
    let patch = version.strip_prefix("0.2.")?;
    (!patch.is_empty() && patch.bytes().all(|byte| byte.is_ascii_digit())).then_some(interface)
}

pub(super) fn allowed_standard_import(name: &str) -> bool {
    matches!(
        standard_name(name),
        Some(
            "wasi:cli/environment"
                | "wasi:cli/exit"
                | "wasi:cli/stdin"
                | "wasi:cli/stdout"
                | "wasi:cli/stderr"
                | "wasi:cli/terminal-input"
                | "wasi:cli/terminal-output"
                | "wasi:cli/terminal-stdin"
                | "wasi:cli/terminal-stdout"
                | "wasi:cli/terminal-stderr"
                | "wasi:clocks/monotonic-clock"
                | "wasi:clocks/wall-clock"
                | "wasi:io/error"
                | "wasi:io/poll"
                | "wasi:io/streams"
                | "wasi:http/types"
                | "wasi:random/random"
                | "wasi:random/insecure"
                | "wasi:random/insecure-seed"
                | "wasi:filesystem/types"
                | "wasi:filesystem/preopens"
        )
    )
}
