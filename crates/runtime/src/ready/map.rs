use std::{fs::File, os::fd::AsRawFd};

use wasmtime::{Engine, component::Component};

use super::sealed::Checked;

#[expect(
    unsafe_code,
    reason = "wasmtime trusts ready-made code; Checked is a nameless copy whose MAC was right"
)]
pub(super) fn map(engine: &Engine, code: &Checked) -> wasmtime::Result<Component> {
    let file: &File = code.file();
    let path = format!("/proc/self/fd/{}", file.as_raw_fd());
    unsafe { Component::deserialize_file(engine, path) }
}
