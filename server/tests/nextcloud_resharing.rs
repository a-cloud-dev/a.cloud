use acloud_core::Cloud;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support;

const SHARES: &str = "/ocs/v2.php/apps/files_sharing/api/v1/shares";
const READ: i64 = 1;
const READ_AND_CHANGE: i64 = 3;
const SHARE: i64 = 16;

struct Person<'a> {
    app: &'a Application,
    name: &'static str,
    authorization: String,
    id: i64,
}

impl<'a> Person<'a> {
    async fn new(app: &'a Application, name: &'static str) -> Self {
        let account = support::member(app, name, false).await;
        let secret = support::app_password(app, &account).await;
        Self {
            app,
            name,
            authorization: support::basic(name, &secret),
            id: account.user.id,
        }
    }

    async fn give(&self, path: &str, to: &Person<'_>, permissions: Option<i64>) -> TestResponse {
        let bits = permissions.map(|bits| bits.to_string());
        let mut form = vec![("path", path), ("shareType", "0"), ("shareWith", to.name)];
        form.extend(bits.as_deref().map(|bits| ("permissions", bits)));
        self.app
            .post(format!("{SHARES}?format=json"))
            .header("authorization", &self.authorization)
            .form(&form[..])
            .await
    }

    async fn change(&self, share: &str, permissions: i64) -> TestResponse {
        self.app
            .put(format!("{SHARES}/{share}?format=json"))
            .header("authorization", &self.authorization)
            .form(&[("permissions", permissions.to_string().as_str())][..])
            .await
    }

    async fn end(&self, share: &str) -> TestResponse {
        self.app
            .delete(format!("{SHARES}/{share}?format=json"))
            .header("authorization", &self.authorization)
            .await
    }

    async fn sees(&self, name: &str) -> bool {
        let found = self
            .app
            .get(format!(
                "/ocs/v2.php/search/providers/files/search?format=json&term={name}"
            ))
            .header("authorization", &self.authorization)
            .await;
        found.assert_ok();
        let entries = &found.json()["ocs"]["data"]["entries"];
        entries
            .as_array()
            .is_some_and(|entries| !entries.is_empty())
    }
}

fn made(answer: &TestResponse) -> Value {
    answer.assert_ok();
    answer.json()["ocs"]["data"].clone()
}

fn id_of(share: &Value) -> String {
    match &share["id"] {
        Value::String(id) => id.clone(),
        other => other.to_string(),
    }
}

async fn three(app: &Application) -> acloud_base::Result<[Person<'_>; 3]> {
    let people = [
        Person::new(app, "alice").await,
        Person::new(app, "bob").await,
        Person::new(app, "cleo").await,
    ];
    let files = app.resolve::<Cloud>().await.files();
    let root = files.root(people[0].id).await?.node.id;
    files.create_dir(people[0].id, root, "Docs").await?;
    Ok(people)
}

#[laravel::test(app = support::app)]
async fn who_may_not_share_passes_nothing_on(app: Application) -> acloud_base::Result<()> {
    let [alice, bob, cleo] = three(&app).await?;
    made(&alice.give("/Docs", &bob, Some(READ_AND_CHANGE)).await);
    assert!(bob.sees("Docs").await);

    bob.give("/Docs", &cleo, Some(READ))
        .await
        .assert_status(403);

    assert!(!cleo.sees("Docs").await);
    Ok(())
}

#[laravel::test(app = support::app)]
async fn nobody_passes_on_more_than_they_have(app: Application) -> acloud_base::Result<()> {
    let [alice, bob, cleo] = three(&app).await?;
    made(&alice.give("/Docs", &bob, Some(READ | SHARE)).await);

    for more in [None, Some(READ_AND_CHANGE)] {
        bob.give("/Docs", &cleo, more).await.assert_status(403);
    }
    assert!(!cleo.sees("Docs").await);

    let passed_on = made(&bob.give("/Docs", &cleo, Some(READ)).await);
    assert_eq!(passed_on["permissions"], READ);
    assert!(cleo.sees("Docs").await);
    let id = id_of(&passed_on);
    bob.change(&id, READ_AND_CHANGE).await.assert_status(403);
    let kept = made(&bob.change(&id, READ | SHARE).await);
    assert_eq!(kept["permissions"], READ | SHARE);
    cleo.change(&id, READ).await.assert_status(404);
    Ok(())
}

#[laravel::test(app = support::app)]
async fn what_was_passed_on_ends_with_the_first_share(app: Application) -> acloud_base::Result<()> {
    let [alice, bob, cleo] = three(&app).await?;
    let first = made(&alice.give("/Docs", &bob, Some(READ | SHARE)).await);
    made(&bob.give("/Docs", &cleo, Some(READ)).await);
    assert!(cleo.sees("Docs").await);

    alice.end(&id_of(&first)).await.assert_ok();

    assert!(!bob.sees("Docs").await);
    assert!(!cleo.sees("Docs").await);
    Ok(())
}

#[laravel::test(app = support::app)]
async fn passing_on_ends_when_the_right_to_share_is_taken(
    app: Application,
) -> acloud_base::Result<()> {
    let [alice, bob, cleo] = three(&app).await?;
    let first = made(&alice.give("/Docs", &bob, Some(READ | SHARE)).await);
    made(&bob.give("/Docs", &cleo, Some(READ)).await);

    made(&alice.change(&id_of(&first), READ).await);

    assert!(bob.sees("Docs").await);
    assert!(!cleo.sees("Docs").await);
    Ok(())
}

#[laravel::test(app = support::app)]
async fn the_apps_are_told_that_shares_can_be_passed_on(app: Application) {
    let answer = app
        .get("/ocs/v2.php/cloud/capabilities?format=json")
        .await
        .json();

    let sharing = &answer["ocs"]["data"]["capabilities"]["files_sharing"];
    assert_eq!(sharing["resharing"], true);
}
