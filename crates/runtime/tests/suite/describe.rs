use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use acloud_runtime::*;

use crate::fixtures;

const COMPILER: &str = env!("CARGO_BIN_EXE_acloud-compile");
const SOON: std::time::Duration = std::time::Duration::from_secs(20);
const NO_COMPILER: &str = "/nonexistent/acloud-compile";
const REFUSED: &[&str] = &[
    r#"(component (import "wasi:sockets/network@0.2.0" (instance)))"#,
    r#"(component (import "zz:unheard/d" (instance)))"#,
    r#"(component (type $r (resource (rep i32))) (export "thing" (type $r)))"#,
    r"(component (core module (func) (start 0)))",
    r"(component (core module (func (result i32))))",
];

fn helper(folder: &Path, script: &str) -> String {
    let path = folder.join("helper");
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path.to_str().unwrap().to_owned()
}

async fn described(program: &str, component: &[u8]) -> Result<Description> {
    describe(Path::new(program), component).await
}

#[tokio::test]
async fn the_helper_describes_an_app_as_the_inspection_does() {
    let app = fixtures::relay("front", &["back", "side"]);

    let found = described(COMPILER, &app).await.unwrap();

    let inspected = inspect(&app, &Limits::default()).unwrap();
    assert_eq!(found, Description::from(&inspected));
    assert_eq!(found.imports.len(), 2);
    assert!(found.exports[0].function_names().next().is_some());
}

#[tokio::test]
async fn the_answer_comes_from_the_helper_and_not_from_the_server() {
    let folder = tempfile::tempdir().unwrap();
    let empty = r#"cat >/dev/null; echo '{"imports":[],"exports":[]}'"#;
    let helper = helper(folder.path(), empty);

    let found = described(&helper, b"no component at all").await.unwrap();

    assert_eq!(found, Description::default());
}

#[tokio::test]
async fn the_helper_refuses_what_the_inspection_refuses_for_the_same_reason() {
    let mut refused: Vec<Vec<u8>> = REFUSED
        .iter()
        .map(|text| wat::parse_str(text).unwrap())
        .collect();
    refused.push(b"no component at all".to_vec());
    refused.push(vec![0; Limits::default().max_component_bytes + 1]);

    for component in refused {
        let expected = inspect(&component, &Limits::default()).unwrap_err();
        for program in [COMPILER, NO_COMPILER] {
            let found = described(program, &component).await.unwrap_err();
            assert_eq!(on_one_line(&found), on_one_line(&expected), "{program}");
        }
    }
}

fn on_one_line(error: &Error) -> String {
    let text = error.to_string();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[tokio::test]
async fn an_app_that_ends_the_helper_is_refused_and_never_reaches_the_server() {
    let folder = tempfile::tempdir().unwrap();
    let app = fixtures::relay("front", &["back"]);

    for end in ["kill -XCPU $$", "exit 101", "head -c 9000000 /dev/zero"] {
        let helper = helper(folder.path(), &format!("cat >/dev/null; {end}"));
        let found = tokio::time::timeout(SOON, described(&helper, &app)).await;
        assert!(
            matches!(found, Ok(Err(Error::Incompatible(_)))),
            "{end}: {found:?}"
        );
    }
}

#[tokio::test]
async fn a_helper_that_cannot_work_leaves_the_inspection_to_the_server() {
    let folder = tempfile::tempdir().unwrap();
    let app = fixtures::relay("front", &["back"]);
    let expected = Description::from(&inspect(&app, &Limits::default()).unwrap());

    for script in ["exit 2", "cat >/dev/null; echo nonsense"] {
        let helper = helper(folder.path(), script);
        assert_eq!(
            described(&helper, &app).await.unwrap(),
            expected,
            "{script}"
        );
    }
    assert_eq!(described(NO_COMPILER, &app).await.unwrap(), expected);
}
