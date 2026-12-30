use crate::common::{Harness, PASSWORD, basic, files};
use acloud_base::audit;
use acloud_core::iam::By;
use acloud_core::identity::Place;
use acloud_core::testing::aging::{age_attempts, age_known_places, known_places};
use acloud_core::users::PasswordBy;
use axum::http::StatusCode;
use sqlx::PgPool;

fn stranger(number: u32) -> String {
    format!("198.51.{}.{}", number / 200, number % 200 + 1)
}

async fn spend_the_budget_of_strangers(harness: &Harness) {
    for number in 0..30 {
        let status = harness
            .guess_from(&stranger(number), "wrong password")
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "guess {number}");
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn one_account_has_one_budget_of_guesses_across_all_addresses(pool: PgPool) {
    let harness = Harness::new(pool).await;

    spend_the_budget_of_strangers(&harness).await;

    let blocked = harness.guess_from("203.0.113.9", PASSWORD).await;
    assert_eq!(blocked, StatusCode::TOO_MANY_REQUESTS);
    let by_app_password = harness
        .guess_from("203.0.113.9", &harness.secret.clone())
        .await;
    assert_eq!(by_app_password, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn strangers_cannot_lock_out_a_place_the_person_has_used(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let home = "192.0.2.10";
    let first = harness.guess_from(home, PASSWORD).await;
    assert_eq!(first, StatusCode::NOT_FOUND);
    let by_token = "192.0.2.11";
    let synced = harness.guess_from(by_token, &harness.secret.clone()).await;
    assert_eq!(synced, StatusCode::NOT_FOUND);

    spend_the_budget_of_strangers(&harness).await;

    for place in [home, by_token] {
        let replica = harness.replica();
        let status = replica.guess_from(place, PASSWORD).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{place}");
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_day_allows_a_hundred_wrong_passwords_of_strangers(pool: PgPool) {
    let harness = Harness::new(pool.clone()).await;
    let mut answered = 0;
    for number in 0..130 {
        if number % 25 == 0 {
            age_attempts(&pool, 3600, &["guess-hour|%", "addr|%"])
                .await
                .unwrap();
        }
        if harness
            .guess_from(&stranger(number), "wrong password")
            .await
            == StatusCode::UNAUTHORIZED
        {
            answered += 1;
        }
    }
    assert_eq!(answered, 100);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_new_password_forgets_the_places_and_frees_the_account(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let home = "192.0.2.10";
    assert_eq!(
        harness.guess_from(home, PASSWORD).await,
        StatusCode::NOT_FOUND
    );
    spend_the_budget_of_strangers(&harness).await;

    let by = By::System("test");
    harness
        .cloud
        .users
        .change_password(
            harness.user.id,
            "another long password".to_owned(),
            PasswordBy::Administrator(&by),
        )
        .await
        .unwrap();

    let again = harness
        .guess_from("203.0.113.9", "another long password")
        .await;
    assert_eq!(again, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn refused_passwords_reach_the_trail_once_an_hour(pool: PgPool) {
    let harness = Harness::new(pool.clone()).await;
    let url = files("x");
    let wrong = basic("alice", "wrong password");
    for _ in 0..3 {
        harness.send_with(Some(&wrong), "GET", &url, &[], "").await;
    }

    let mut connection = harness.cloud.base.connection().await.unwrap();
    let csv = audit::export(&mut connection, &audit::Filter::default())
        .await
        .unwrap();
    let written = String::from_utf8(csv).unwrap();
    assert_eq!(written.matches("auth.login,fail").count(), 1, "{written}");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_place_ends_with_disabling_and_after_ninety_days(pool: PgPool) {
    let harness = Harness::new(pool.clone()).await;
    harness.guess_from("192.0.2.10", PASSWORD).await;
    assert_eq!(known_places(&pool).await.unwrap(), 1);

    age_known_places(&pool, 91 * 86_400).await.unwrap();
    let pruned = harness.cloud.identity.guesses.prune_places().await.unwrap();
    assert_eq!((pruned, known_places(&pool).await.unwrap()), (1, 0));

    let (root, _) = harness.second_user("root").await;
    harness.cloud.users.set_admin(root.id, true).await.unwrap();
    harness.guess_from("192.0.2.12", PASSWORD).await;
    harness
        .cloud
        .users
        .set_disabled(&By::System("test"), harness.user.id, true)
        .await
        .unwrap();
    assert_eq!(known_places(&pool).await.unwrap(), 0);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn an_account_keeps_its_thirty_two_newest_networks(pool: PgPool) {
    let harness = Harness::new(pool.clone()).await;
    for number in 1..=40u8 {
        let address = format!("192.0.2.{number}");
        let replica = harness.replica();
        replica.guess_from(&address, &replica.secret.clone()).await;
    }
    assert_eq!(known_places(&pool).await.unwrap(), 32);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn all_known_networks_share_one_budget_of_a_day(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let networks: Vec<String> = (1..=20).map(|number| format!("192.0.2.{number}")).collect();
    for network in &networks {
        let replica = harness.replica();
        let status = replica.guess_from(network, &harness.secret.clone()).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    let mut answered = 0;
    for network in &networks {
        for _ in 0..8 {
            let status = harness.guess_from(network, "wrong password").await;
            answered += u32::from(status == StatusCode::UNAUTHORIZED);
        }
    }

    assert_eq!(answered, 100);
    let guesses = &harness.cloud.identity.guesses;
    let browser = [Place::browser("the laptop")];
    guesses.know(harness.user.id, &browser).await.unwrap();
    assert!(guesses.admit("alice", &browser).await.is_ok());
}

#[sqlx::test(migrations = "../core/migrations")]
async fn revoking_an_app_password_forgets_the_networks(pool: PgPool) {
    let harness = Harness::new(pool.clone()).await;
    harness
        .guess_from("192.0.2.10", &harness.secret.clone())
        .await;
    let browser = [Place::browser("the laptop")];
    let guesses = &harness.cloud.identity.guesses;
    guesses.know(harness.user.id, &browser).await.unwrap();
    assert_eq!(known_places(&pool).await.unwrap(), 2);

    let tokens = &harness.cloud.tokens;
    let listed = tokens.list(harness.user.id).await.unwrap();
    tokens.revoke(harness.user.id, listed[0].id).await.unwrap();

    assert_eq!(known_places(&pool).await.unwrap(), 1);
    assert!(
        guesses
            .has_signed_in_from(harness.user.id, &browser)
            .await
            .unwrap()
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_forgotten_browser_secret_never_counts_again(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let browser = [Place::browser("the laptop")];
    let guesses = &harness.cloud.identity.guesses;
    guesses.know(harness.user.id, &browser).await.unwrap();

    let by = By::System("test");
    let password = "another long password".to_owned();
    let change = PasswordBy::Administrator(&by);
    harness
        .cloud
        .users
        .change_password(harness.user.id, password, change)
        .await
        .unwrap();
    guesses.know(harness.user.id, &browser).await.unwrap();

    assert!(
        !guesses
            .has_signed_in_from(harness.user.id, &browser)
            .await
            .unwrap()
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn an_old_device_with_a_removed_app_password_counts_once(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let tokens = &harness.cloud.tokens;
    let (token, stale) = tokens.issue(harness.user.id, "old phone").await.unwrap();
    tokens.revoke(harness.user.id, token.id).await.unwrap();

    for number in 0..60 {
        let status = harness.guess_from(&stranger(number), &stale).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "retry {number}");
    }

    let status = harness.guess_from("203.0.113.9", PASSWORD).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

async fn claim_from_ten_networks(harness: &Harness) -> Vec<String> {
    let networks: Vec<String> = (1..=10).map(|number| format!("192.0.2.{number}")).collect();
    for network in &networks {
        let replica = harness.replica();
        let status = replica.guess_from(network, &harness.secret.clone()).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    networks
}

async fn codes_answered(harness: &Harness, pool: &PgPool, networks: &[String]) -> u32 {
    let mut answered = 0;
    for number in 0..150 {
        if number % 25 == 0 {
            let aged = age_attempts(pool, 900, &["2fa|%", "2fa-strangers|%"]).await;
            assert!(aged.is_ok(), "{aged:?}");
        }
        let factors = &harness.cloud.identity.factors;
        let network = &networks[number % networks.len()];
        answered += u32::from(factors.guess(harness.user.id, network).await.is_ok());
    }
    answered
}

#[sqlx::test(migrations = "../core/migrations")]
async fn an_app_password_makes_no_network_that_may_guess_more_codes(pool: PgPool) {
    let harness = Harness::new(pool.clone()).await;
    let networks = claim_from_ten_networks(&harness).await;

    assert_eq!(codes_answered(&harness, &pool, &networks).await, 100);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn app_password_networks_cannot_use_up_those_of_completed_sign_ins(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let home = "203.0.113.20";
    assert_eq!(
        harness.guess_from(home, PASSWORD).await,
        StatusCode::NOT_FOUND
    );
    let networks = claim_from_ten_networks(&harness).await;
    for network in &networks {
        for _ in 0..12 {
            harness.guess_from(network, "wrong password").await;
        }
    }
    let spent = harness.guess_from(&networks[0], "wrong password").await;
    assert_eq!(spent, StatusCode::TOO_MANY_REQUESTS);
    spend_the_budget_of_strangers(&harness).await;

    let owner = harness.replica().guess_from(home, PASSWORD).await;

    assert_eq!(owner, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_completed_sign_in_lifts_a_network_for_good(pool: PgPool) {
    let harness = Harness::new(pool.clone()).await;
    let home = "203.0.113.20";
    let claim = harness.replica();
    claim.guess_from(home, &harness.secret.clone()).await;
    assert_eq!(
        harness.guess_from(home, PASSWORD).await,
        StatusCode::NOT_FOUND
    );
    let again = harness.replica();
    again.guess_from(home, &harness.secret.clone()).await;
    let guesses = &harness.cloud.identity.guesses;
    let place = [Place::network(home).unwrap()];
    assert!(
        guesses
            .has_signed_in_from(harness.user.id, &place)
            .await
            .unwrap()
    );

    let tokens = &harness.cloud.tokens;
    let listed = tokens.list(harness.user.id).await.unwrap();
    tokens.revoke(harness.user.id, listed[0].id).await.unwrap();

    assert_eq!(known_places(&pool).await.unwrap(), 1);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_sign_in_that_loses_its_app_password_leaves_no_network(pool: PgPool) {
    let harness = Harness::new(pool.clone()).await;
    let tokens = &harness.cloud.tokens;
    let (token, _) = tokens.issue(harness.user.id, "old phone").await.unwrap();
    let guesses = &harness.cloud.identity.guesses;
    let place = [Place::app_network("192.0.2.30").unwrap()];

    tokens.revoke(harness.user.id, token.id).await.unwrap();
    let id = harness.user.id;
    guesses
        .know_by_app_password(id, token.id, &place)
        .await
        .unwrap();

    assert_eq!(known_places(&pool).await.unwrap(), 0);
}
