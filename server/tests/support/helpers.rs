#![expect(clippy::expect_used)]

use std::path::{Path, PathBuf};

use acloud_render::Protection;

fn missing(program: &Path, package: &str) -> Option<String> {
    let name = program.file_name().unwrap_or_default().to_string_lossy();
    (!program.is_file()).then(|| {
        format!("this test needs {name}, build it first: cargo build -p {package} --bin {name}")
    })
}

fn refused(protection: Protection) -> Option<&'static str> {
    (protection == Protection::Refused).then_some(
        "this test needs acloud-render, which refuses to work without Landlock: \
         run the tests with ACLOUD_ALLOW_UNCONFINED=1",
    )
}

pub fn compiler() -> PathBuf {
    let program = acloud_runtime::compiler_program().expect("the folder of this test");
    assert_eq!(missing(&program, "acloud-runtime"), None);
    program
}

pub fn require_renderer() {
    let program = acloud_render::child_program().expect("the folder of this test");
    assert_eq!(missing(&program, "acloud-render"), None);
    assert_eq!(refused(Protection::of_this_kernel()), None);
}

#[test]
fn a_missing_helper_is_named_with_the_command_that_builds_it() {
    let said = missing(Path::new("/nonexistent/acloud-compile"), "acloud-runtime");

    assert_eq!(
        said.as_deref(),
        Some(
            "this test needs acloud-compile, build it first: \
             cargo build -p acloud-runtime --bin acloud-compile"
        )
    );
}

#[test]
fn only_a_renderer_that_refuses_to_work_asks_for_the_variable() {
    assert!(refused(Protection::Refused).is_some());
    for works in [Protection::Complete, Protection::Missing] {
        assert_eq!(refused(works), None);
    }
}

pub fn logo() -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(8, 8)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("a picture");
    bytes.into_inner()
}
