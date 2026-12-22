use sqlx::PgPool;

use crate::calendar_invites::{ALICE, Setup, answer, invitation, save, setup, status_of, stored};

const BOB_BY_PATH: &str = "/remote.php/dav/principals/users/bob/";
const MALLORY_BY_NAME: &str = "principal:principals/users/mallory";

async fn invite(setup: &Setup, organizer: &str, guests: &[&str]) -> Vec<String> {
    let data = invitation("plan", "20260601T100000Z", organizer, guests);
    save(setup, setup.alice, "plan", &data).await.not_notified
}

async fn status_at(setup: &Setup, reader: i64, guest: &str) -> String {
    status_of(&stored(setup, reader, "plan").await, guest)
}

#[sqlx::test]
async fn a_guest_chosen_by_user_name_is_invited_and_answers(db: PgPool) {
    let setup = setup(db).await;
    sqlx::query("UPDATE users SET email = NULL WHERE id = $1")
        .bind(setup.mallory)
        .execute(&setup.world.db)
        .await
        .unwrap();
    let not_notified = invite(&setup, ALICE, &[BOB_BY_PATH, MALLORY_BY_NAME]).await;
    assert!(not_notified.is_empty(), "{not_notified:?}");

    for (id, guest) in [(setup.bob, BOB_BY_PATH), (setup.mallory, MALLORY_BY_NAME)] {
        assert_eq!(status_at(&setup, id, guest).await, "NEEDS-ACTION");
        answer(&setup, id, "plan", guest, "ACCEPTED").await;
        let seen = status_at(&setup, setup.alice, guest).await;
        assert_eq!(seen, "ACCEPTED", "{guest}");
    }
}

#[sqlx::test]
async fn an_organizer_without_an_address_invites_and_unknown_names_are_reported(db: PgPool) {
    let setup = setup(db).await;
    sqlx::query("UPDATE users SET email = NULL")
        .execute(&setup.world.db)
        .await
        .unwrap();
    let organizer = "principal:principals/users/alice";
    let guests = [BOB_BY_PATH, "principal:principals/users/nobody"];
    let not_notified = invite(&setup, organizer, &guests).await;
    assert_eq!(not_notified, vec!["nobody"]);
    let waiting = status_at(&setup, setup.bob, BOB_BY_PATH).await;
    assert_eq!(waiting, "NEEDS-ACTION");
}
