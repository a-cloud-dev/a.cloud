#![expect(clippy::expect_used)]

use app::support::Account;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

use crate::files::upload;
use crate::support;

struct Reader<'a> {
    app: &'a Application,
    account: Account,
    url: String,
}

impl<'a> Reader<'a> {
    async fn of(app: &'a Application, name: &str, content: &[u8]) -> Self {
        let account = support::member(app, "alice", false).await;
        let created = upload(app, &account, name, content.to_vec(), "").await;
        let id = created.json()["id"].as_i64().expect("id");
        Self {
            app,
            account,
            url: format!("/files/{id}/content"),
        }
    }

    async fn get(&self, headers: &[(&'static str, &str)]) -> TestResponse {
        let mut asked = self.app.get(&self.url).acting_as(&self.account);
        for (name, value) in headers {
            asked = asked.header(name, *value);
        }
        asked.await
    }

    async fn tag(&self) -> String {
        let whole = self.get(&[]).await;
        whole.header("etag").expect("etag").to_owned()
    }
}

#[laravel::test(app = support::app)]
async fn a_part_is_only_given_of_the_version_that_was_asked_for(app: Application) {
    let reader = Reader::of(&app, "hello.txt", b"hello world").await;
    let tag = reader.tag().await;
    let part = ("range", "bytes=0-4");

    let same = reader.get(&[part, ("if-range", &tag)]).await;
    assert_eq!(
        (same.status().as_u16(), same.text().as_str()),
        (206, "hello")
    );
    for stale in ["\"other\"", "Fri, 01 Jan 2100 00:00:00 GMT"] {
        let whole = reader.get(&[part, ("if-range", stale)]).await;
        let found = (whole.status().as_u16(), whole.text());
        assert_eq!(found, (200, "hello world".to_owned()), "{stale}");
    }
}

#[laravel::test(app = support::app)]
async fn a_known_version_is_not_sent_again(app: Application) {
    let reader = Reader::of(&app, "hello.txt", b"hello world").await;
    let tag = reader.tag().await;
    let known = [
        tag.clone(),
        "*".to_owned(),
        format!("W/{tag}"),
        format!("\"other\", {tag}"),
    ];
    for tags in &known {
        reader
            .get(&[("if-none-match", tags)])
            .await
            .assert_status(304);
    }
    reader
        .get(&[("if-none-match", "\"other\"")])
        .await
        .assert_status(200);
}

#[laravel::test(app = support::app)]
async fn ranges_are_cut_at_the_end_and_what_is_no_range_gets_the_whole(app: Application) {
    let reader = Reader::of(&app, "hello.txt", b"hello world").await;
    let answers = [
        ("bytes=6-500", 206, "world"),
        ("bytes=-500", 206, "hello world"),
        ("bytes=11-", 416, ""),
        ("bytes=0-1,5-6", 200, "hello world"),
        ("items=0-1", 200, "hello world"),
        ("bytes=a-b", 200, "hello world"),
    ];
    for (range, status, body) in answers {
        let answer = reader.get(&[("range", range)]).await;
        let found = (answer.status().as_u16(), answer.text());
        assert_eq!(found, (status, body.to_owned()), "{range}");
    }
}

#[laravel::test(app = support::app)]
async fn a_range_that_names_nothing_is_answered_as_for_the_apps(app: Application) {
    let reader = Reader::of(&app, "hello.txt", b"hello world").await;
    for (range, status) in [("bytes=-0", 416), ("bytes=5-2", 200)] {
        let answer = reader.get(&[("range", range)]).await;
        assert_eq!(answer.status().as_u16(), status, "{range}");
    }
}
