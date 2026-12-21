#![expect(dead_code, clippy::expect_used)]

mod support;

use acloud_api::{CreateTexProjectResponse, TexPresenceResponse, TexProjectView};
use acloud_plugins::sdk::{generate_keypair_hex, parse_signing_key};
use acloud_plugins::{build_acpkg, sign_bytes};
use app::support::Account;
use laravel::testing::prelude::*;

const TEX_WAT: &str = r#"
(module
  (memory (export "memory") 1)
  (func (export "acloud_health") (result i32) (i32.const 1))
)
"#;

const TEX_MANIFEST: &str = r#"
id = "tex"
name = "TeX"
version = "1.0.0"
description = "Test TeX plugin"
runtime = "wasm"
entry = "plugin.wasm"
icon = "assets/icon.svg"

[network]
default_min_zone = "public"

[capabilities]
scopes = ["files:read", "files:write"]

[[contributes.editors]]
id = "latex"
title = "TeX"
extensions = [".tex", ".ltx"]
mime_types = ["application/x-tex", "text/x-tex"]
mode = "canvas"
entry = "assets/editor.html"
capabilities = ["view", "edit"]

[[contributes.editors.templates]]
id = "paper"
label = "Paper"
folder = "TeX"
main = "main.tex"
"#;

fn plugin_app() -> Application {
    app::testing::configure()
        .with_envs([("ACLOUD_TRUST_ZONE_HEADER", "true")])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

async fn install_tex_plugin(app: &Application, admin: &Account) {
    let (priv_hex, pub_hex) = generate_keypair_hex();
    let signing_key = parse_signing_key(&priv_hex).expect("parse signing key");
    let wasm = wat::parse_str(TEX_WAT).expect("compile wat");
    let pkg = build_acpkg(
        TEX_MANIFEST,
        Some(&wasm),
        &[
            ("assets/templates/latex/paper/main.tex", b"{{title:latex}}"),
            ("assets/templates/latex/paper/sections/a.tex", b"Chapter"),
            ("assets/icon.svg", b"<svg/>"),
            ("assets/editor.html", b"<!doctype html><html></html>"),
        ],
    )
    .expect("build acpkg");
    let sig_hex = sign_bytes(&pkg, &signing_key);
    app.post("/admin/store/upload")
        .acting_as(admin)
        .header("x-acloud-zone", "admin")
        .header("x-acloud-public-key", &pub_hex)
        .header("x-acloud-granted-scopes", r#"["files:read","files:write"]"#)
        .header("x-acloud-signature", &sig_hex)
        .body(pkg)
        .await
        .assert_ok();
}

async fn assert_subfile_lifecycle(app: &Application, admin: &Account, main_id: i64) {
    let added = app
        .post(format!("/files/{main_id}/tex-project"))
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .json(json!({ "path": "sections/appendix.tex" }))
        .await;
    added.assert_ok();
    let project: TexProjectView =
        serde_json::from_value(added.json()).expect("parse added project");
    assert!(
        project
            .files
            .iter()
            .any(|f| f.path == "sections/appendix.tex")
    );

    let renamed = app
        .patch(format!("/files/{main_id}/tex-project"))
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .json(json!({
            "path": "sections/appendix.tex",
            "nextPath": "sections/proofs.tex"
        }))
        .await;
    renamed.assert_ok();
    let project: TexProjectView =
        serde_json::from_value(renamed.json()).expect("parse renamed project");
    assert!(
        !project
            .files
            .iter()
            .any(|f| f.path == "sections/appendix.tex")
    );
    assert!(
        project
            .files
            .iter()
            .any(|f| f.path == "sections/proofs.tex")
    );

    let deleted = app
        .delete(format!("/files/{main_id}/tex-project"))
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .json(json!({ "path": "sections/proofs.tex" }))
        .await;
    deleted.assert_ok();
    let project: TexProjectView =
        serde_json::from_value(deleted.json()).expect("parse deleted project");
    assert!(
        !project
            .files
            .iter()
            .any(|f| f.path == "sections/proofs.tex")
    );
}

async fn assert_rejects_unsafe_mutations(app: &Application, admin: &Account, main_id: i64) {
    app.delete(format!("/files/{main_id}/tex-project"))
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .json(json!({ "path": "main.tex" }))
        .await
        .assert_status(422);

    app.post(format!("/files/{main_id}/tex-project"))
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .json(json!({ "path": "../escape.tex" }))
        .await
        .assert_status(422);
}

#[laravel::test(app = plugin_app)]
async fn tex_projects_create_list_add_rename_and_delete_subfiles(app: Application) {
    let admin = support::member(&app, "texadmin", true).await;
    install_tex_plugin(&app, &admin).await;

    let created = app
        .post("/files/tex-projects")
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(json!({
            "name": "Quantum Paper",
            "template": "journal"
        }))
        .await;
    created.assert_ok();
    let created: CreateTexProjectResponse =
        serde_json::from_value(created.json()).expect("parse create response");
    let main_id = created.main_id;

    let initial = app
        .get(format!("/files/{main_id}/tex-project"))
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .await;
    initial.assert_ok();
    let project: TexProjectView =
        serde_json::from_value(initial.json()).expect("parse project view");
    assert_eq!(project.name, "Quantum Paper");
    let paths: Vec<_> = project.files.iter().map(|f| f.path.as_str()).collect();
    assert!(paths.contains(&"main.tex"));
    assert!(paths.contains(&"sections/abstract.tex"));
    assert!(paths.contains(&"sections/introduction.tex"));
    assert!(paths.contains(&"references.bib"));

    assert_subfile_lifecycle(&app, &admin, main_id).await;
    assert_package_and_presence(&app, &admin, main_id).await;
    assert_rejects_unsafe_mutations(&app, &admin, main_id).await;
}

async fn assert_package_and_presence(app: &Application, admin: &Account, main_id: i64) {
    let installed = app
        .post(format!("/files/{main_id}/tex-project"))
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .json(json!({
            "path": "packages/siunitx.sty",
            "text": "\\ProvidesPackage{siunitx}\n\\newcommand{\\SI}[2]{#1\\,#2}\n"
        }))
        .await;
    installed.assert_ok();
    let project: TexProjectView =
        serde_json::from_value(installed.json()).expect("parse package project");
    assert!(project.project_entry.is_some());
    assert!(
        project
            .files
            .iter()
            .any(|f| f.path == "packages/siunitx.sty" && f.text.contains("ProvidesPackage"))
    );

    let presence = app
        .post(format!("/files/{main_id}/tex-project/presence"))
        .acting_as(admin)
        .header("x-acloud-zone", "public")
        .json(json!({ "activePath": "sections/introduction.tex", "line": 4 }))
        .await;
    presence.assert_ok();
    let state: TexPresenceResponse =
        serde_json::from_value(presence.json()).expect("parse presence");
    assert_eq!(state.collaborators.len(), 1);
    assert_eq!(
        state.collaborators[0].active_path,
        "sections/introduction.tex"
    );
    assert_eq!(state.collaborators[0].line, 4);
    assert!(
        state
            .revisions
            .iter()
            .any(|r| r.path == "packages/siunitx.sty")
    );
}

#[laravel::test(app = plugin_app)]
async fn tex_compile_requires_enabled_plugin_and_authorized_project(app: Application) {
    let admin = support::member(&app, "compileowner", true).await;
    let other = support::member(&app, "compileother", false).await;
    let request = json!({
        "engine": "pdflatex",
        "mainFile": "main.tex",
        "files": [{ "path": "main.tex", "text": "test" }]
    });
    app.post("/files/1/tex-project/compile")
        .header("accept", "application/json")
        .json(request.clone())
        .await
        .assert_status(401);
    app.post("/files/1/tex-project/compile")
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(request.clone())
        .await
        .assert_status(404);
    install_tex_plugin(&app, &admin).await;
    let created = app
        .post("/files/tex-projects")
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(json!({ "name": "Private", "template": "blank" }))
        .await;
    created.assert_ok();
    let project: CreateTexProjectResponse =
        serde_json::from_value(created.json()).expect("parse project");
    let denied = app
        .post(format!("/files/{}/tex-project/compile", project.main_id))
        .acting_as(&other)
        .header("x-acloud-zone", "public")
        .json(request)
        .await;
    assert!(matches!(denied.status().as_u16(), 403 | 404));
}

#[laravel::test(app = plugin_app)]
async fn installed_editor_creates_a_project_from_its_own_template(app: Application) {
    let admin = support::member(&app, "templatemember", true).await;
    install_tex_plugin(&app, &admin).await;
    let url = "/files/plugin-projects/tex/latex";
    let created = app
        .post(url)
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(json!({"name":"A&B", "template":"paper"}))
        .await;
    created.assert_ok();
    let result: CreateTexProjectResponse =
        serde_json::from_value(created.json()).expect("template result");
    let response = app
        .get(format!("/files/{}/tex-project", result.main_id))
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .await;
    response.assert_ok();
    let project: TexProjectView = serde_json::from_value(response.json()).expect("project files");
    assert!(
        project
            .files
            .iter()
            .any(|f| f.path == "sections/a.tex" && f.text == "Chapter")
    );
    assert!(
        project
            .files
            .iter()
            .any(|f| f.path == "main.tex" && f.text == r"A\&B")
    );
    app.post(url)
        .acting_as(&admin)
        .header("x-acloud-zone", "public")
        .json(json!({"name":"Other", "template":"../paper"}))
        .await
        .assert_status(422);
}
