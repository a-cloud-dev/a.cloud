use acloud_core::Cloud;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support;

const SHAREES: &str = "/ocs/v2.php/apps/files_sharing/api/v1/sharees";
const KINDS: [&str; 7] = [
    "users",
    "groups",
    "remotes",
    "remote_groups",
    "emails",
    "circles",
    "rooms",
];

struct Phone<'a> {
    app: &'a Application,
    authorization: String,
}

impl<'a> Phone<'a> {
    async fn of_alice(app: &'a Application) -> Self {
        let account = support::member(app, "alice", false).await;
        let secret = support::app_password(app, &account).await;
        Self {
            app,
            authorization: support::basic("alice", &secret),
        }
    }

    async fn ask(&self, query: &str) -> TestResponse {
        self.app
            .get(format!(
                "{SHAREES}?format=json&itemType=file&lookup=false&{query}"
            ))
            .header("authorization", &self.authorization)
            .await
    }

    async fn found(&self, query: &str) -> Value {
        let answer = self.ask(query).await;
        answer.assert_ok();
        answer.json()["ocs"]["data"].clone()
    }
}

fn names(list: &Value) -> Vec<&str> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one["value"]["shareWith"].as_str())
        .collect()
}

#[laravel::test(app = support::app)]
async fn an_answer_has_every_list_the_apps_read(app: Application) {
    let phone = Phone::of_alice(&app).await;
    support::member(&app, "bobby", false).await;

    let found = phone.found("search=bob&page=1&perPage=50").await;

    for kind in KINDS {
        assert!(found[kind].is_array(), "{kind}");
        assert!(found["exact"][kind].is_array(), "exact {kind}");
    }
    let bobby = &found["users"][0];
    assert_eq!(bobby["label"], "bobby");
    assert_eq!(bobby["value"]["shareType"], 0);
    assert_eq!(bobby["value"]["shareWith"], "bobby");
}

#[laravel::test(app = support::app)]
async fn who_is_typed_exactly_is_found_however_many_come_before(app: Application) {
    let phone = Phone::of_alice(&app).await;
    for name in ["a-max", "b-max", "max"] {
        support::member(&app, name, false).await;
    }

    let first = phone.found("search=Max&page=1&perPage=1").await;
    assert_eq!(names(&first["exact"]["users"]), ["max"]);
    assert_eq!(names(&first["users"]), ["a-max"]);

    let all = phone.found("search=max&page=1&perPage=50").await;
    assert_eq!(names(&all["exact"]["users"]), ["max"]);
    assert_eq!(names(&all["users"]), ["a-max", "b-max"]);
}

#[laravel::test(app = support::app)]
async fn the_next_page_goes_on_where_the_last_ended(app: Application) -> acloud_base::Result<()> {
    let phone = Phone::of_alice(&app).await;
    let cloud = app.resolve::<Cloud>().await;
    for name in ["bob-a", "bob-b", "bob-c"] {
        support::member(&app, name, false).await;
        acloud_core::testing::groups::create(&cloud, &format!("{name}s")).await?;
    }

    let first = phone.found("search=bob&page=1&perPage=2").await;
    assert_eq!(names(&first["users"]), ["bob-a", "bob-b"]);
    assert_eq!(names(&first["groups"]), ["bob-as", "bob-bs"]);
    let second = phone.found("search=bob&page=2&perPage=2").await;
    assert_eq!(names(&second["users"]), ["bob-c"]);
    assert_eq!(names(&second["groups"]), ["bob-cs"]);

    phone.ask("search=bob&page=0").await.assert_status(400);
    phone.ask("search=bob&perPage=0").await.assert_status(400);
    Ok(())
}
