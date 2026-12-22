use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn a_file_shared_alone_without_its_folder_obeys_its_own_share() {
    let mut server = setup_root().await;
    make_member(&server, "bob").await;
    let root = root_id(&mut server).await;
    let folder = folder_named(&mut server, root, "Private").await;
    let id = create_office(&mut server, folder, "document", "Alone").await;
    let revision = editor(&mut server, id).await["revision"]
        .as_str()
        .expect("revision")
        .to_owned();
    let bytes = corpus("docx/lo-report.docx");
    let put = |revision: &str| {
        Request::new(
            "PUT",
            &format!("/office/{id}/bytes?revision={revision}&checkpoint=1"),
        )
        .header("content-type", "application/octet-stream")
        .bytes(bytes.clone())
    };
    let share_id = share_folder(&mut server, id, "bob", "viewer").await;

    sign_in(&mut server, "bob").await;
    assert_eq!(editor(&mut server, id).await["readOnly"]["code"], "viewer");
    let (status, _) = server.send(put(&revision)).await;
    assert_eq!(status, 403, "a viewer of a single file cannot save");

    sign_in(&mut server, "root").await;
    let editor_share = json!({"role": "editor", "expiresAt": null, "password": {"kind": "keep"}});
    let request = Request::new("PUT", &format!("/shares/{share_id}")).json(&editor_share);
    assert_eq!(server.send(request).await.0, 200);
    sign_in(&mut server, "bob").await;
    assert!(editor(&mut server, id).await["readOnly"].is_null());
    let (status, saved) = server.send(put(&revision)).await;
    assert_eq!(status, 200, "an editor of a single file saves: {saved}");
}

pub async fn make_member(server: &Running, name: &str) {
    let made = command(&server.environment)
        .args([
            "user:create",
            name,
            "--display-name",
            name,
            "--password",
            PASSWORD,
        ])
        .status()
        .expect("user:create");
    assert!(made.success());
}
