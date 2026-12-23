use acloud_core::collections::{Kind, Role};
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::caldav::{CAL, event, put};
use crate::common::Harness;

const BOB: &str = "/remote.php/dav/calendars/bob/";

fn email<'a>(
    harness: &'a Harness,
    id: i64,
    address: &'a str,
) -> impl std::future::Future<Output = acloud_core::Result<()>> + 'a {
    acloud_core::testing::set_email(&harness.cloud.db, id, address)
}

fn invite(uid: &str, organizer: &str, guest: &str, status: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260602T090000Z\r\nDTEND:20260602T100000Z\r\nSUMMARY:Planung\r\nORGANIZER:mailto:{organizer}\r\nATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:{guest}\r\nATTENDEE;PARTSTAT={status}:mailto:{organizer}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

#[sqlx::test(migrations = "../core/migrations")]
async fn saving_an_event_with_guests_schedules_and_answers_flow_back(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (bob, secret) = harness.second_user("bob").await;
    email(&harness, harness.user.id, "alice@example.org")
        .await
        .unwrap();
    email(&harness, bob.id, "bob@example.org").await.unwrap();
    let created = put(
        &harness,
        &format!("{CAL}personal/plan.ics"),
        &invite("plan-1", "alice@example.org", "bob@example.org", "ACCEPTED"),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let mine = harness
        .send("GET", &format!("{CAL}personal/plan.ics"), &[], "")
        .await
        .text()
        .replace("\r\n ", "");
    assert!(mine.contains("SCHEDULE-STATUS=1.2"), "{mine}");
    let copy = harness
        .send_as(
            "bob",
            &secret,
            "GET",
            &format!("{BOB}personal/plan-1.ics"),
            &[],
            "",
        )
        .await;
    assert_eq!(
        copy.status,
        StatusCode::OK,
        "the invitation sits in bob's default calendar"
    );
    let inbox = harness
        .send_as(
            "bob",
            &secret,
            "PROPFIND",
            &format!("{BOB}inbox/"),
            &[("depth", "1"), ("content-type", "application/xml")],
            "",
        )
        .await
        .text();
    assert!(
        inbox.contains("schedule-inbox") && inbox.contains("method=REQUEST"),
        "{inbox}"
    );
    let principal = harness.send_as("bob", &secret, "PROPFIND", "/remote.php/dav/principals/users/bob/", &[("depth", "0"), ("content-type", "application/xml")], r#"<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:schedule-inbox-URL/><c:schedule-outbox-URL/><c:calendar-user-address-set/></d:prop></d:propfind>"#).await.text();
    assert!(
        principal.contains("/remote.php/dav/calendars/bob/inbox/")
            && principal.contains("mailto:bob@example.org"),
        "{principal}"
    );

    let accepted = copy
        .text()
        .replace("PARTSTAT=NEEDS-ACTION", "PARTSTAT=ACCEPTED");
    let answer = harness
        .send_as(
            "bob",
            &secret,
            "PUT",
            &format!("{BOB}personal/plan-1.ics"),
            &[("content-type", "text/calendar")],
            accepted,
        )
        .await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);
    let boss = harness
        .send("GET", &format!("{CAL}personal/plan.ics"), &[], "")
        .await
        .text()
        .replace("\r\n ", "");
    assert!(
        boss.contains("PARTSTAT=ACCEPTED") && boss.matches("PARTSTAT=ACCEPTED").count() == 2,
        "bob's answer reached alice's event: {boss}"
    );
    let replies = harness
        .send(
            "PROPFIND",
            &format!("{CAL}inbox/"),
            &[("depth", "1"), ("content-type", "application/xml")],
            "",
        )
        .await
        .text();
    assert!(replies.contains("method=REPLY"), "{replies}");

    let removed = harness
        .send("DELETE", &format!("{CAL}personal/plan.ics"), &[], "")
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);
    let cancelled = harness
        .send_as(
            "bob",
            &secret,
            "GET",
            &format!("{BOB}personal/plan-1.ics"),
            &[],
            "",
        )
        .await
        .text();
    assert!(cancelled.contains("STATUS:CANCELLED"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn forged_organisers_send_nothing_and_the_outbox_only_answers_free_busy(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (bob, bob_secret) = harness.second_user("bob").await;
    let (mallory, secret) = harness.second_user("mallory").await;
    email(&harness, harness.user.id, "alice@example.org")
        .await
        .unwrap();
    email(&harness, bob.id, "bob@example.org").await.unwrap();
    email(&harness, mallory.id, "mallory@example.org")
        .await
        .unwrap();
    let forged = invite(
        "forged-1",
        "alice@example.org",
        "bob@example.org",
        "ACCEPTED",
    );
    let made = harness
        .send_as(
            "mallory",
            &secret,
            "PUT",
            "/remote.php/dav/calendars/mallory/personal/forged.ics",
            &[("content-type", "text/calendar")],
            forged,
        )
        .await;
    assert_eq!(made.status, StatusCode::CREATED);
    assert_eq!(
        harness
            .send_as(
                "bob",
                &bob_secret,
                "GET",
                &format!("{BOB}personal/forged-1.ics"),
                &[],
                ""
            )
            .await
            .status,
        StatusCode::NOT_FOUND,
        "nobody invites in someone else's name"
    );
    let none = harness
        .send_as(
            "bob",
            &bob_secret,
            "PROPFIND",
            &format!("{BOB}inbox/"),
            &[("depth", "1"), ("content-type", "application/xml")],
            "",
        )
        .await
        .text();
    assert!(!none.contains("method="), "{none}");
    let outbox = "/remote.php/dav/calendars/mallory/outbox/";
    let event_request = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:x\r\nDTSTART:20260602T090000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    assert_eq!(
        harness
            .send_as(
                "mallory",
                &secret,
                "POST",
                outbox,
                &[("content-type", "text/calendar")],
                event_request
            )
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    put(
        &harness,
        &format!("{CAL}personal/busy.ics"),
        &event("busy", "20260602T090000Z", ""),
    )
    .await;
    let ask = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REQUEST\r\nBEGIN:VFREEBUSY\r\nDTSTART:20260601T000000Z\r\nDTEND:20260603T000000Z\r\nORGANIZER:mailto:mallory@example.org\r\nATTENDEE:mailto:alice@example.org\r\nATTENDEE:mailto:nobody@example.org\r\nEND:VFREEBUSY\r\nEND:VCALENDAR\r\n";
    let hidden = harness
        .send_as(
            "mallory",
            &secret,
            "POST",
            outbox,
            &[("content-type", "text/calendar")],
            ask,
        )
        .await;
    assert_eq!(hidden.status, StatusCode::OK);
    let text = hidden.text();
    assert!(
        text.contains("3.8;No authority")
            && text.contains("3.7;Invalid calendar user")
            && !text.contains("FREEBUSY"),
        "{text}"
    );
    harness
        .cloud
        .collections
        .share_with_user(
            harness.user.id,
            Kind::Calendar,
            "personal",
            mallory.id,
            Role::Busy,
        )
        .await
        .unwrap();
    let shown = harness
        .send_as(
            "mallory",
            &secret,
            "POST",
            outbox,
            &[("content-type", "text/calendar")],
            ask,
        )
        .await
        .text();
    assert!(
        shown.contains("FREEBUSY;FBTYPE=BUSY:20260602T090000Z/20260602T090001Z")
            || shown.contains("FREEBUSY;FBTYPE=BUSY:"),
        "{shown}"
    );
    assert!(
        harness
            .send_as(
                "mallory",
                &secret,
                "PROPFIND",
                &format!("{CAL}personal_shared_by_alice/"),
                &[("depth", "0")],
                ""
            )
            .await
            .status
            == StatusCode::NOT_FOUND,
        "busy-only is no calendar over DAV"
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn people_named_by_the_server_are_invited_and_phones_read_the_answer(pool: PgPool) {
    let harness = Harness::new(pool).await;
    let (bob, secret) = harness.second_user("bob").await;
    let organizer = acloud_core::calendar::address_of(&harness.user.username);
    let guest = acloud_core::calendar::address_of(&bob.username);
    let sent = invite("trip", "alice@example.org", "bob@example.org", "ACCEPTED")
        .replace("mailto:alice@example.org", &organizer)
        .replace("mailto:bob@example.org", &guest);
    let path = format!("{CAL}personal/trip.ics");
    let created = put(&harness, &path, &sent).await;
    assert_eq!(created.status, StatusCode::CREATED);

    let copy = format!("{BOB}personal/trip.ics");
    let invited = harness.send_as("bob", &secret, "GET", &copy, &[], "").await;
    let accepted = invited
        .text()
        .replace("\r\n ", "")
        .replace("PARTSTAT=NEEDS-ACTION", "PARTSTAT=ACCEPTED");
    let headers = [("content-type", "text/calendar")];
    let answered = harness
        .send_as("bob", &secret, "PUT", &copy, &headers, accepted)
        .await;
    assert!(answered.status.is_success(), "{}", answered.text());

    let mine = harness.send("GET", &path, &[], "").await.text();
    let mine = mine.replace("\r\n ", "");
    let line = mine.lines().find(|line| line.ends_with(&guest)).unwrap();
    assert!(line.contains("PARTSTAT=ACCEPTED"), "{line}");
    assert!(mine.contains(&format!("ORGANIZER:{organizer}")), "{mine}");
}
