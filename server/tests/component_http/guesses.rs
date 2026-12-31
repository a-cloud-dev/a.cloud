use acloud_core::Cloud;
use acloud_core::testing::aging::age_attempts;
use acloud_core::testing::holds::audit_details;
use futures_util::future::join_all;
use serde_json::{Value, json};

use crate::component_http::file_limits::{Bench, MILL, grinding};
use crate::component_http::lesser_keys::with_token;

const STORED: &str = "test-only-stored";
const LIMIT: usize = 10;
const AN_HOUR: i64 = 3_600;
const REACHED: &str = "component.secret.guessed";

struct Guesser {
    bench: Bench,
    writer: String,
}

impl Guesser {
    async fn open() -> Self {
        let bench = Bench::open(&[grinding(MILL)]).await;
        let first = bench.file(&with_token(STORED));
        bench.world.applied(&bench.key, &first).await;
        let writer = Self::key(&bench).await;
        Self { bench, writer }
    }

    async fn key(bench: &Bench) -> String {
        let abilities = ["apps:read", "apps:write"];
        bench.world.manager_key("home", &abilities, json!({})).await
    }

    async fn plan(&self, key: &str, value: &str) -> (u16, Value) {
        let body = json!({ "wanted": self.bench.file(&with_token(value)) });
        self.bench.world.tell(key, "/manage/v1/plan", body).await
    }

    async fn guesses(&self) {
        for guess in 0..LIMIT {
            let (status, answer) = self.plan(&self.writer, &format!("test-only-{guess}")).await;
            assert_eq!(
                (status, &answer["code"]),
                (409, &json!("needs_approval")),
                "{guess}: {answer}"
            );
        }
    }

    async fn trail(&self) -> usize {
        let cloud = self.bench.world.app.resolve::<Cloud>().await;
        let text = audit_details(&cloud.db, REACHED).await;
        text.expect("the trail").len()
    }
}

#[tokio::test]
async fn after_ten_wrong_values_also_the_right_one_is_not_compared() {
    let guesser = Guesser::open().await;
    guesser.guesses().await;

    let (right, answer) = guesser.plan(&guesser.writer, STORED).await;
    let (wrong, same) = guesser.plan(&guesser.writer, "test-only-other").await;
    let second = Guesser::key(&guesser.bench).await;
    let (elsewhere, _) = guesser.plan(&second, STORED).await;

    assert_eq!((right, wrong, elsewhere), (429, 429, 429), "{answer}");
    assert_eq!(answer, same);
    assert!(!answer.to_string().contains("test-only"), "{answer}");
    assert_eq!(guesser.trail().await, 1);

    let cloud = guesser.bench.world.app.resolve::<Cloud>().await;
    let aged = age_attempts(&cloud.db, AN_HOUR, &["app-secret|%"]).await;
    aged.expect("an hour later");
    let (later, plan) = guesser.plan(&guesser.writer, STORED).await;
    assert_eq!((later, &plan["isChanging"]), (200, &json!(false)), "{plan}");
}

#[tokio::test]
async fn a_key_that_approves_is_not_counted() {
    let guesser = Guesser::open().await;
    for guess in 0..=LIMIT {
        let value = format!("test-only-{guess}");
        let (status, plan) = guesser.plan(&guesser.bench.key, &value).await;
        assert_eq!(status, 200, "{plan}");
    }
    let (status, plan) = guesser.plan(&guesser.writer, STORED).await;
    assert_eq!(status, 200, "{plan}");

    guesser.guesses().await;
    let (status, plan) = guesser.plan(&guesser.bench.key, STORED).await;
    assert_eq!(
        (status, &plan["isChanging"]),
        (200, &json!(false)),
        "{plan}"
    );
}

#[tokio::test]
async fn an_unchanged_file_is_planned_as_often_as_one_likes() {
    let guesser = Guesser::open().await;
    for _ in 0..LIMIT * 2 {
        let (status, plan) = guesser.plan(&guesser.writer, STORED).await;
        assert_eq!(status, 200, "{plan}");
    }
    guesser.guesses().await;
    assert_eq!(guesser.plan(&guesser.writer, STORED).await.0, 429);
}

#[tokio::test]
async fn guesses_at_the_same_time_are_counted_one_by_one() {
    let guesser = Guesser::open().await;
    let values: Vec<String> = (0..LIMIT * 2)
        .map(|one| format!("test-only-{one}"))
        .collect();

    let plans = values.iter().map(|one| guesser.plan(&guesser.writer, one));
    let answers = join_all(plans).await;

    let compared = answers.iter().filter(|(status, _)| *status == 409).count();
    let refused = answers.iter().filter(|(status, _)| *status == 429).count();
    assert_eq!((compared, refused), (LIMIT, LIMIT), "{answers:?}");
    assert_eq!(guesser.trail().await, 1);
}
