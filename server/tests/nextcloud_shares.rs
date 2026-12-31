#![expect(clippy::expect_used)]

use acloud_core::Cloud;
use acloud_core::testing::groups;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use tower::ServiceExt;

use crate::support;

const SHARES: &str = "/ocs/v2.php/apps/files_sharing/api/v1/shares";

struct Owner<'a> {
    app: &'a Application,
    authorization: String,
}

impl<'a> Owner<'a> {
    async fn with_docs(app: &'a Application) -> acloud_base::Result<Self> {
        let account = support::member(app, "alice", false).await;
        let secret = support::app_password(app, &account).await;
        let files = app.resolve::<Cloud>().await.files();
        let root = files.root(account.user.id).await?.node.id;
        files.create_dir(account.user.id, root, "Docs").await?;
        Ok(Self {
            app,
            authorization: support::basic("alice", &secret),
        })
    }

    async fn link(&self, terms: &[(&str, &str)]) -> TestResponse {
        let mut form = vec![("path", "/Docs"), ("shareType", "3")];
        form.extend_from_slice(terms);
        self.app
            .post(format!("{SHARES}?format=json"))
            .header("authorization", &self.authorization)
            .form(form)
            .await
    }

    async fn change(&self, id: &str, form: &[(&str, &str)]) -> TestResponse {
        self.app
            .put(format!("{SHARES}/{id}?format=json"))
            .header("authorization", &self.authorization)
            .form(form)
            .await
    }

    async fn all(&self) -> serde_json::Value {
        let listed = self
            .app
            .get(format!("{SHARES}?format=json"))
            .header("authorization", &self.authorization)
            .await;
        listed.assert_ok();
        listed.json()["ocs"]["data"].clone()
    }

    async fn opens(&self, token: &str, password: &str) -> bool {
        let answer = self
            .app
            .post(format!("/s/{token}/unlock"))
            .json(json!({ "password": password }))
            .await;
        answer.status().is_redirection()
    }
}

fn text<'a>(share: &'a serde_json::Value, field: &str) -> &'a str {
    share[field].as_str().unwrap_or_default()
}

#[laravel::test(app = support::app)]
async fn a_link_with_a_date_that_is_none_is_not_made(app: Application) {
    let alice = Owner::with_docs(&app).await.expect("a folder");

    let refused = alice.link(&[("expireDate", "next week")]).await;
    refused.assert_status(404);
    assert_eq!(refused.json()["ocs"]["meta"]["statuscode"], 404);
    assert_eq!(alice.all().await, json!([]));

    alice
        .link(&[("expireDate", "2099-01-31")])
        .await
        .assert_ok();
    assert_eq!(alice.all().await[0]["expiration"], "2099-01-31 00:00:00");
}

#[laravel::test(app = support::app)]
async fn a_date_that_is_none_changes_nothing_and_an_empty_one_ends_the_limit(app: Application) {
    let alice = Owner::with_docs(&app).await.expect("a folder");
    alice
        .link(&[("expireDate", "2099-01-31")])
        .await
        .assert_ok();
    let before = alice.all().await;
    let id = text(&before[0], "id");

    for wrong in ["next week", "2099-13-01", "31.01.2099"] {
        let form = [("expireDate", wrong), ("password", "a new password")];
        let answer = alice.change(id, &form).await;
        answer.assert_status(400);
        assert_eq!(answer.json()["ocs"]["meta"]["statuscode"], 400, "{wrong}");
        assert_eq!(alice.all().await, before, "{wrong}");
    }

    for (form, expected) in [
        (("expireDate", "2099-02-28"), json!("2099-02-28 00:00:00")),
        (
            ("expireDate", "\"2099-03-01\""),
            json!("2099-03-01 00:00:00"),
        ),
        (("permissions", "1"), json!("2099-03-01 00:00:00")),
        (("expireDate", ""), json!(null)),
    ] {
        alice.change(id, &[form]).await.assert_ok();
        assert_eq!(alice.all().await[0]["expiration"], expected, "{form:?}");
    }
}

#[laravel::test(app = support::app)]
async fn a_link_keeps_its_password_when_a_phone_sends_the_shown_one_back(app: Application) {
    let alice = Owner::with_docs(&app).await.expect("a folder");
    let first = "harbour light 42";
    alice.link(&[("password", first)]).await.assert_ok();
    let link = alice.all().await[0].clone();
    let (id, token, shown) = (
        text(&link, "id"),
        text(&link, "token"),
        text(&link, "password"),
    );
    assert!(alice.opens(token, first).await);
    assert!(!shown.is_empty() && shown != first);

    let as_ios_sends_it = [
        ("permissions", "1"),
        ("password", shown),
        ("expireDate", ""),
        ("hideDownload", "false"),
    ];
    alice.change(id, &as_ios_sends_it).await.assert_ok();

    assert!(alice.opens(token, first).await);
    assert!(!alice.opens(token, shown).await);
}

#[laravel::test(app = support::app)]
async fn the_password_of_a_link_is_changed_and_an_empty_one_takes_it_away(app: Application) {
    let alice = Owner::with_docs(&app).await.expect("a folder");
    let first = "harbour light 42";
    alice.link(&[("password", first)]).await.assert_ok();
    let link = alice.all().await[0].clone();
    let (id, token) = (text(&link, "id"), text(&link, "token"));

    let second = "another light 43";
    let changed = alice.change(id, &[("password", second)]).await;
    changed.assert_ok();
    assert!(alice.opens(token, second).await);
    assert!(!alice.opens(token, first).await);

    alice.change(id, &[("permissions", "1")]).await.assert_ok();
    assert!(!alice.all().await[0]["password"].is_null());
    alice.change(id, &[("password", "")]).await.assert_ok();
    assert!(alice.all().await[0]["password"].is_null());
}

#[laravel::test(app = support::app)]
async fn the_shown_text_is_no_password_for_a_link_without_one(app: Application) {
    let alice = Owner::with_docs(&app).await.expect("a folder");
    alice.link(&[]).await.assert_ok();
    let link = alice.all().await[0].clone();

    let answer = alice.change(text(&link, "id"), &[("password", "1")]).await;
    answer.assert_status(400);
}

#[laravel::test(app = support::app)]
async fn a_refusal_says_that_links_are_turned_off(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let alice = Owner::with_docs(&app).await.expect("a folder");
    alice.link(&[]).await.assert_ok();
    let link = alice.all().await[0].clone();
    app.put("/admin/settings")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .json(json!({
            "name": "a.cloud", "language": "en", "startPage": "home", "linksEnabled": false,
            "linkExpiryDays": 0, "linkPasswordRequired": false, "nextcloudClients": true
        }))
        .await
        .assert_redirect();

    let made = alice.link(&[]).await;
    let changed = alice
        .change(text(&link, "id"), &[("permissions", "1")])
        .await;

    for refused in [made, changed] {
        refused.assert_status(403);
        let said = &refused.json()["ocs"]["meta"]["message"];
        assert_eq!(said, "Links are turned off on this server");
    }
}

#[laravel::test(app = support::app)]
async fn another_website_cannot_write_with_what_a_browser_remembers(app: Application) {
    let alice = Owner::with_docs(&app).await.expect("a folder");
    let form = [("path", "/Docs"), ("shareType", "3")];

    for site in ["cross-site", "same-site"] {
        app.post(format!("{SHARES}?format=json"))
            .header("authorization", &alice.authorization)
            .header("sec-fetch-site", site)
            .form(form)
            .await
            .assert_forbidden();
        app.get("/ocs/v2.php/core/getapppassword")
            .header("authorization", support::basic("alice", support::PASSWORD))
            .header("sec-fetch-site", site)
            .await
            .assert_forbidden();
    }
    assert_eq!(alice.all().await, json!([]));

    for site in ["same-origin", "none"] {
        app.post(format!("{SHARES}?format=json"))
            .header("authorization", &alice.authorization)
            .header("sec-fetch-site", site)
            .form(form)
            .await
            .assert_ok();
    }
}

#[laravel::test(app = support::app)]
async fn a_foreign_origin_cannot_write_without_saying_which_site_it_is(app: Application) {
    let alice = Owner::with_docs(&app).await.expect("a folder");
    app.boot().await.expect("boot");
    let cloud = app.resolve::<acloud_core::Cloud>().await;
    let router = app::http::server::router(&app, &cloud);
    let share = |origin: Option<&str>| {
        let mut request = axum::http::Request::post(format!("{SHARES}?format=json"))
            .header("authorization", &alice.authorization)
            .header("ocs-apirequest", "true")
            .header("content-type", "application/x-www-form-urlencoded");
        if let Some(origin) = origin {
            request = request.header("origin", origin);
        }
        let body = axum::body::Body::from("path=%2FDocs&shareType=3");
        let request = request.body(body).expect("request");
        let answered = router.clone().oneshot(request);
        async { answered.await.expect("response").status().as_u16() }
    };

    for origin in ["https://evil.example", "null", "http://localhost:8081"] {
        assert_eq!(share(Some(origin)).await, 403, "{origin}");
    }
    assert_eq!(alice.all().await, json!([]));

    assert_eq!(share(Some("http://localhost")).await, 200);
    assert_eq!(share(None).await, 200);
}

async fn received(app: &Application, authorization: &str, query: &str) -> serde_json::Value {
    let listed = app
        .get(format!("{SHARES}?format=json&shared_with_me=true{query}"))
        .header("authorization", authorization)
        .await;
    listed.assert_ok();
    listed.json()["ocs"]["data"].clone()
}

async fn shared_with_bob(app: &Application, alice: &Owner<'_>) -> String {
    let bob = support::member(app, "bob", false).await;
    let secret = support::app_password(app, &bob).await;
    let bobs = support::basic("bob", &secret);
    let cloud = app.resolve::<Cloud>().await;
    let crew = groups::create(&cloud, "crew").await.expect("a group").id;
    groups::set_members(&cloud, crew, &[bob.user.id])
        .await
        .expect("a member");
    let files = cloud.files();
    let owner = cloud.users.find_by_username("alice").await.expect("alice");
    let root = files.root(owner.id).await.expect("root").node.id;
    files
        .create_dir(owner.id, root, "Plans")
        .await
        .expect("plans");
    alice.link(&[]).await.assert_ok();
    for (path, share_type, with) in [("/Docs", "0", "bob"), ("/Plans", "1", "crew")] {
        let form = [
            ("path", path),
            ("shareType", share_type),
            ("shareWith", with),
        ];
        app.post(format!("{SHARES}?format=json"))
            .header("authorization", &alice.authorization)
            .form(form)
            .await
            .assert_ok();
    }

    bobs
}

#[laravel::test(app = support::app)]
async fn what_others_share_with_a_person_is_listed_as_shared_with_them(app: Application) {
    let alice = Owner::with_docs(&app).await.expect("a folder");
    let bobs = shared_with_bob(&app, &alice).await;

    let all = received(&app, &bobs, "").await;
    let of_docs = received(&app, &bobs, "&path=%2FDocs").await;
    let of_alice = received(&app, &alice.authorization, "").await;

    let told: Vec<_> = all
        .as_array()
        .into_iter()
        .flatten()
        .map(|share| {
            (
                text(share, "path"),
                share["share_type"].as_i64(),
                text(share, "uid_owner"),
                share["can_delete"].as_bool(),
            )
        })
        .collect();
    assert_eq!(
        told,
        [
            ("/Docs", Some(0), "alice", Some(false)),
            ("/Plans", Some(1), "alice", Some(false)),
        ]
    );
    assert_eq!(of_docs.as_array().map(Vec::len), Some(1), "{of_docs}");
    assert_eq!(of_alice, json!([]));
}
