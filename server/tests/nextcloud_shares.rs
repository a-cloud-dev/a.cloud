use acloud_core::Cloud;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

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
