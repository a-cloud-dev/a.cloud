use crate::support;
use laravel::testing::prelude::*;

fn fresh() -> serde_json::Value {
    serde_json::json!({ "identity": { "confirmed": acloud_base::secret::unix_now() } })
}

async fn client(app: &Application, name: &str) -> (String, String) {
    let account = support::member(app, name, false).await;
    let secret = support::app_password(app, &account).await;

    (name.to_owned(), secret)
}

#[laravel::test(app = support::app)]
async fn status_php_reports_the_installation(app: Application) {
    let response = app.get("/status.php").await;

    response
        .assert_ok()
        .assert_json(json!({"installed": true, "maintenance": false, "needsDbUpgrade": false, "version": "35.0.4.1", "versionstring": "35.0.4"}));
}

#[laravel::test(app = support::app)]
async fn capabilities_answer_on_both_ocs_versions_without_unserved_features(app: Application) {
    app.get("/ocs/v1.php/cloud/capabilities?format=json")
        .await
        .assert_ok()
        .assert_json(
            json!({"ocs": {"meta": {"status": "ok", "statuscode": 100, "message": "OK"}, "data": {
                "version": {"major": 35, "minor": 0, "micro": 4, "string": "35.0.4", "edition": ""},
                "capabilities": {"core": {"pollinterval": 60}, "dav": {"chunking": "1.0"}}
            }}}),
        );

    let v2 = app
        .get("/ocs/v2.php/cloud/capabilities")
        .header("accept", "application/json")
        .await;
    v2.assert_ok()
        .assert_json(json!({"ocs": {"meta": {"statuscode": 200}}}));
    let capabilities = &v2.json()["ocs"]["data"]["capabilities"];
    for absent in [
        "end-to-end-encryption",
        "notifications",
        "notify_push",
        "user_status",
    ] {
        assert!(
            capabilities.get(absent).is_none(),
            "{absent} must not be advertised"
        );
    }
    assert!(capabilities["dav"].get("bulkupload").is_none());
    assert!(capabilities["files"].get("locking").is_none());
    assert!(capabilities["files"].get("directEditing").is_none());
    assert_eq!(capabilities["files"]["versioning"], false);
}

#[laravel::test(app = support::app)]
async fn cloud_user_answers_in_json_and_xml_on_both_versions(app: Application) {
    let (login, secret) = client(&app, "alice").await;
    let authorization = support::basic(&login, &secret);

    app.get("/ocs/v1.php/cloud/user?format=json")
        .header("authorization", &authorization)
        .await
        .assert_ok()
        .assert_json(
            json!({"ocs": {"meta": {"statuscode": 100}, "data": {"id": "alice", "enabled": true}}}),
        );
    app.get("/ocs/v2.php/cloud/user")
        .header("authorization", &authorization)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({"ocs": {"meta": {"statuscode": 200}, "data": {"id": "alice"}}}));
    app.get("/ocs/v2.php/cloud/user")
        .header("authorization", &authorization)
        .await
        .assert_ok()
        .assert_see("<id>alice</id>");
}

#[laravel::test(app = support::app)]
async fn ocs_requests_without_credentials_get_an_ocs_failure(app: Application) {
    let response = app.get("/ocs/v2.php/cloud/user?format=json").await;

    response
        .assert_unauthorized()
        .assert_header_contains("www-authenticate", "Basic")
        .assert_json(json!({"ocs": {"meta": {"status": "failure", "statuscode": 997}}}));
}

#[laravel::test(app = support::app)]
async fn the_terms_of_service_endpoint_does_not_exist(app: Application) {
    let (login, secret) = client(&app, "alice").await;

    app.get("/ocs/v2.php/apps/terms_of_service/terms?format=json")
        .header("authorization", support::basic(&login, &secret))
        .await
        .assert_not_found();
}

#[laravel::test(app = support::app)]
async fn login_flow_v2_polls_with_the_token_in_the_body_or_the_query(app: Application) {
    let account = support::member(&app, "alice", false).await;
    for path in ["/index.php/login/v2", "/login/v2"] {
        let started = app.post(path).header("user-agent", "Nextcloud-iOS").await;
        started.assert_ok();
        let flow = started.json();
        let poll = flow["poll"]["token"]
            .as_str()
            .expect("poll token")
            .to_owned();
        let endpoint = flow["poll"]["endpoint"]
            .as_str()
            .expect("endpoint")
            .to_owned();
        let login = flow["login"].as_str().expect("login url").to_owned();
        assert!(endpoint.starts_with("http://localhost/"));
        let token = login.rsplit('/').next().expect("login token").to_owned();

        app.post(format!("/index.php/login/v2/poll?token={poll}"))
            .await
            .assert_not_found();
        app.post("/index.php/login/v2/poll")
            .form([("token", poll.as_str())])
            .await
            .assert_not_found();

        app.post(format!("/login/flow/{token}"))
            .acting_as(&account)
            .with_session(fresh())
            .await
            .assert_redirect();

        let approved = app
            .post(format!("/index.php/login/v2/poll?token={poll}"))
            .await;
        approved.assert_ok();
        let credentials = approved.json();
        assert_eq!(credentials["loginName"], "alice");
        assert_eq!(credentials["server"], "http://localhost");
        assert!(
            credentials["appPassword"]
                .as_str()
                .is_some_and(|secret| !secret.is_empty())
        );
    }
}

#[laravel::test(app = support::app)]
async fn app_passwords_are_revoked_by_the_client(app: Application) {
    let (login, secret) = client(&app, "alice").await;
    let authorization = support::basic(&login, &secret);

    app.delete("/ocs/v2.php/core/apppassword?format=json")
        .header("authorization", &authorization)
        .await
        .assert_ok();
    app.get("/ocs/v2.php/cloud/user?format=json")
        .header("authorization", &authorization)
        .await
        .assert_unauthorized();
}

#[laravel::test(app = support::app)]
async fn avatars_are_generated_pngs(app: Application) {
    let response = app.get("/index.php/avatar/alice/64").await;

    response
        .assert_ok()
        .assert_header("content-type", "image/png");
    assert!(response.text().starts_with("\u{FFFD}PNG"));
}

#[laravel::test(app = support::app)]
async fn huge_avatar_sizes_are_capped_and_repeated_requests_match(app: Application) {
    let first = app.get("/index.php/avatar/alice/2048").await;
    first.assert_ok().assert_header("content-type", "image/png");
    let second = app.get("/index.php/avatar/alice/100000").await;
    second.assert_ok();

    assert_eq!(first.text(), second.text());
}

#[laravel::test(app = support::app)]
async fn webfinger_does_not_exist(app: Application) {
    app.get("/.well-known/webfinger?resource=acct:alice@localhost")
        .await
        .assert_not_found();
}

#[laravel::test(app = support::app)]
async fn link_shares_can_be_created_listed_and_deleted_over_ocs(app: Application) {
    let (login, secret) = client(&app, "alice").await;
    let authorization = support::basic(&login, &secret);
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let user = cloud.users.find_by_username("alice").await.expect("alice");
    let root = cloud.files().root(user.id).await.expect("root");
    cloud
        .files()
        .create_dir(user.id, root.node.id, "Docs")
        .await
        .expect("folder");

    let created = app
        .post("/ocs/v2.php/apps/files_sharing/api/v1/shares?format=json")
        .header("authorization", &authorization)
        .form([("path", "/Docs"), ("shareType", "3")])
        .await;
    created.assert_ok().assert_json(
        json!({"ocs": {"data": {"share_type": 3, "path": "/Docs", "item_type": "folder"}}}),
    );
    let id = created.json()["ocs"]["data"]["id"]
        .as_str()
        .expect("id")
        .to_owned();

    app.get("/ocs/v2.php/apps/files_sharing/api/v1/shares?format=json&path=/Docs")
        .header("authorization", &authorization)
        .await
        .assert_ok()
        .assert_json(json!({"ocs": {"data": [{"id": id}]}}));
    app.delete(format!(
        "/ocs/v2.php/apps/files_sharing/api/v1/shares/{id}?format=json"
    ))
    .header("authorization", &authorization)
    .await
    .assert_ok();
}

#[laravel::test(app = support::app)]
async fn capabilities_list_the_verified_checksums_and_repeat_the_status(app: Application) {
    let capabilities = app
        .get("/ocs/v2.php/cloud/capabilities?format=json")
        .await
        .json();
    let status = app.get("/status.php").await.json();

    let data = &capabilities["ocs"]["data"]["capabilities"];
    assert_eq!(
        data["checksums"]["supportedTypes"],
        json!(["SHA1", "ADLER32"])
    );
    assert_eq!(data["checksums"]["preferredUploadType"], "SHA1");
    assert_eq!(data["core"]["status"], status);
}

#[laravel::test(app = support::app)]
async fn quota_reports_upstream_special_values_when_unlimited_and_real_numbers_when_limited(
    app: Application,
) {
    let (login, secret) = client(&app, "alice").await;
    let authorization = support::basic(&login, &secret);

    app.get("/ocs/v2.php/cloud/user?format=json")
        .header("authorization", &authorization)
        .await
        .assert_json(json!({"ocs": {"data": {"quota": {"quota": -3, "free": -2, "total": -2, "used": 0, "relative": 0}}}}));

    support::member(&app, "root", true).await;
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let user = cloud.users.find_by_username("alice").await.expect("alice");
    cloud
        .users
        .update(
            &acloud_core::iam::By::System("test"),
            user.id,
            &acloud_core::users::UserUpdate {
                display_name: user.display_name.clone(),
                email: None,
                is_admin: false,
                is_disabled: false,
                quota_bytes: Some(1000),
            },
        )
        .await
        .expect("limit the quota");

    app.get("/ocs/v2.php/cloud/user?format=json")
        .header("authorization", &authorization)
        .await
        .assert_json(json!({"ocs": {"data": {"quota": {"quota": 1000, "free": 1000, "total": 1000, "used": 0}}}}));
}

#[laravel::test(app = support::app)]
async fn app_passwords_are_handed_out_only_for_the_real_password(app: Application) {
    let (login, secret) = client(&app, "alice").await;

    let issued = app
        .get("/ocs/v2.php/core/getapppassword?format=json")
        .header("authorization", support::basic(&login, support::PASSWORD))
        .await;
    issued.assert_ok();
    assert!(
        issued.json()["ocs"]["data"]["apppassword"]
            .as_str()
            .is_some_and(|value| value.len() == 72)
    );
    app.get("/ocs/v2.php/core/getapppassword?format=json")
        .header("authorization", support::basic(&login, &secret))
        .await
        .assert_forbidden();
}

#[laravel::test(app = support::app)]
async fn previews_resolve_by_file_id_or_path(app: Application) {
    let (login, secret) = client(&app, "alice").await;
    let authorization = support::basic(&login, &secret);
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let user = cloud.users.find_by_username("alice").await.expect("alice");
    let root = cloud.files().root(user.id).await.expect("root");
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        80,
        40,
        image::Rgb([10, 90, 200]),
    ))
    .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
    .expect("encode");
    let blob = cloud
        .blobs
        .store(
            futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(png))]),
            None,
            (),
        )
        .await
        .expect("store")
        .0;
    let entry = cloud
        .files()
        .put(
            user.id,
            acloud_core::testing::filing::Put::new(root.node.id, "photo.png", blob),
        )
        .await
        .expect("put")
        .entry;

    let by_id = app
        .get(format!(
            "/index.php/core/preview?fileId={}&x=64&y=64",
            entry.node.id
        ))
        .header("authorization", &authorization)
        .await;
    by_id
        .assert_ok()
        .assert_header("content-type", "image/webp");
    app.get("/index.php/core/preview.png?file=/photo.png&x=64&y=64")
        .header("authorization", &authorization)
        .await
        .assert_ok();
    app.get("/index.php/core/preview?fileId=999999&x=64&y=64")
        .header("authorization", &authorization)
        .await
        .assert_not_found();
}

#[laravel::test(app = support::app)]
async fn sharee_search_and_autocomplete_find_users_and_groups(app: Application) {
    let (login, secret) = client(&app, "alice").await;
    support::member(&app, "bobby", false).await;
    let authorization = support::basic(&login, &secret);
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    acloud_core::testing::groups::create(&cloud, "Bobbers")
        .await
        .expect("group");

    let sharees = app
        .get("/ocs/v2.php/apps/files_sharing/api/v1/sharees?format=json&search=bob&itemType=file")
        .header("authorization", &authorization)
        .await;
    sharees.assert_ok().assert_json(json!({"ocs": {"data": {
        "users": [{"value": {"shareType": 0, "shareWith": "bobby"}}],
        "groups": [{"value": {"shareType": 1, "shareWith": "Bobbers"}}]
    }}}));
    app.get("/ocs/v2.php/core/autocomplete/get?format=json&search=bob")
        .header("authorization", &authorization)
        .await
        .assert_ok()
        .assert_json(json!({"ocs": {"data": [{"id": "bobby", "source": "users"}, {"id": "Bobbers", "source": "groups"}]}}));
}

#[laravel::test(app = support::app)]
async fn notifications_answer_with_an_empty_list(app: Application) {
    let (login, secret) = client(&app, "alice").await;

    app.get("/ocs/v2.php/apps/notifications/api/v2/notifications?format=json")
        .header("authorization", support::basic(&login, &secret))
        .await
        .assert_ok()
        .assert_json(json!({"ocs": {"data": []}}));
}
