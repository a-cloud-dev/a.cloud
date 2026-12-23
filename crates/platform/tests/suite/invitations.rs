use acloud_core::users::UserUpdate;

use crate::harness::Env;

fn meeting(organizer: &str, guest: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:trip\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260310T090000Z\r\nDTEND:20260310T100000Z\r\nRRULE:FREQ=YEARLY\r\nSUMMARY:Trip\r\nORGANIZER;CN=Ada Lovelace:{organizer}\r\nATTENDEE;CN=Bob;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:{guest}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_chosen_by_id_is_invited_and_the_organizer_sees_the_answer() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada, env.bob);
    let found = env.done(ada, &["addresses", &format!("{bob},{ada}")]).await;
    let (guest, organizer) = found.split_once(',').unwrap();
    assert_eq!(guest, "principal:principals/users/bob");
    let calendars = env.done(ada, &["cols", "calendar"]).await;
    let calendar = calendars.split('|').next().unwrap();

    env.stored(ada, calendar, "trip", &meeting(organizer, guest))
        .await;
    let waiting = env.done(bob, &["invitations"]).await;
    assert!(waiting.ends_with("/trip|Trip|Ada Lovelace"), "{waiting}");
    let own = waiting.split('/').next().unwrap();
    env.done(bob, &["respond", own, "trip", "accepted"]).await;

    for (person, book) in [(ada, calendar), (bob, own)] {
        let named = env.done(person, &["line", book, "trip", "ORGANIZER"]).await;
        assert!(
            named.contains("CN=Ada Lovelace") && named.ends_with(organizer),
            "{named}"
        );
        let answer = env.done(person, &["line", book, "trip", "ATTENDEE"]).await;
        assert!(
            answer.contains("PARTSTAT=ACCEPTED") && answer.ends_with(guest),
            "{answer}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn addresses_name_only_people_who_can_be_invited() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada, env.bob);
    let unknown = env
        .as_user(ada, &["addresses", &format!("{bob},999999")])
        .await;
    let many = vec![ada.to_string(); 201].join(",");
    let limited = env.as_user(ada, &["addresses", &many]).await;
    let left = UserUpdate {
        display_name: "Bob".to_owned(),
        email: None,
        is_admin: false,
        is_disabled: true,
        quota_bytes: None,
    };
    env.cloud.users.update(bob, &left).await.unwrap();
    let disabled = env.as_user(ada, &["addresses", &bob.to_string()]).await;

    assert_eq!(unknown, disabled);
    assert!(unknown.to_lowercase().contains("not"), "{unknown}");
    assert!(limited.contains("at most 200"), "{limited}");
}

#[tokio::test(flavor = "multi_thread")]
async fn my_addresses_are_the_user_name_and_the_mail_address() {
    let env = Env::new().await;
    acloud_core::testing::set_email(&env.cloud.db, env.ada, "Ada@Example.org")
        .await
        .unwrap();

    let mine = env.done(env.ada, &["my-addresses"]).await;
    let others = env.done(env.bob, &["my-addresses"]).await;

    assert_eq!(
        mine,
        "principal:principals/users/ada,mailto:Ada@Example.org"
    );
    assert!(!others.contains("ada"), "{others}");
}
