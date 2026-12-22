use acloud_core::collections::Kind;
use acloud_core::files::Condition;
use sqlx::PgPool;

use crate::calendar_invites::{ALICE, BOB, inbox, invitation, save, setup, stored};

#[sqlx::test]
async fn removing_a_guest_cancels_the_event_in_their_calendar(db: PgPool) {
    let setup = setup(db).await;
    let data = invitation("series", "20260601T100000Z", ALICE, &[BOB]);
    let weekly = data.replace("SUMMARY", "RRULE:FREQ=WEEKLY;COUNT=6\r\nSUMMARY");
    save(&setup, setup.alice, "series", &weekly).await;
    let without: String = stored(&setup, setup.alice, "series")
        .await
        .split_inclusive("\r\n")
        .filter(|line| !(line.starts_with("ATTENDEE") && line.contains(BOB)))
        .collect();

    save(&setup, setup.alice, "series", &without).await;

    assert!(
        stored(&setup, setup.bob, "series")
            .await
            .contains("STATUS:CANCELLED")
    );
    assert_eq!(inbox(&setup, setup.bob).await[0].method, "CANCEL");
}

#[sqlx::test]
async fn forged_organisers_and_forged_answers_do_nothing(db: PgPool) {
    let setup = setup(db).await;
    let calendars = &setup.world.cloud.calendars;
    let mallory = calendars.user_by_id(setup.mallory).await.unwrap();
    let forged = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//x//EN\r\nBEGIN:VEVENT\r\nUID:forged-1\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260601T100000Z\r\nDTEND:20260601T110000Z\r\nSUMMARY:Von Alice\r\nORGANIZER:mailto:alice@example.org\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:bob@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let prepared = calendars
        .prepare(&mallory, None, Some(forged))
        .await
        .unwrap();
    assert!(
        prepared.deliveries.is_empty(),
        "an organiser that is not the writer sends nothing"
    );
    let own = forged.replace("mailto:alice@example.org", "mailto:mallory@example.org");
    let private = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//x//EN\r\nBEGIN:VEVENT\r\nUID:forged-1\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260601T100000Z\r\nDTEND:20260601T110000Z\r\nSUMMARY:Bobs Privates\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    setup
        .world
        .cloud
        .collections
        .put(
            setup.bob,
            Kind::Calendar,
            "personal",
            "private.ics",
            private,
            Condition::None,
        )
        .await
        .unwrap();
    let hijack = own.replace("mailto:alice@example.org", "mailto:mallory@example.org");
    let invite = calendars
        .prepare(&mallory, None, Some(&hijack))
        .await
        .unwrap();
    calendars.deliver(&invite).await;
    let kept = setup
        .world
        .cloud
        .collections
        .object_by_uid(setup.bob, Kind::Calendar, "personal", "forged-1")
        .await
        .unwrap();
    assert!(
        kept.data.contains("Bobs Privates") && !kept.data.contains("Von Alice"),
        "an invitation never overwrites an event of someone else: {}",
        kept.data
    );
    let bob = calendars.user_by_id(setup.bob).await.unwrap();
    let carol_copy = forged.replace(
        "mailto:bob@example.org",
        "mailto:bob@example.org\r\nATTENDEE;PARTSTAT=ACCEPTED:mailto:carol@example.org",
    );
    let edited = calendars
        .prepare(&bob, Some(forged), Some(&carol_copy))
        .await
        .unwrap();
    assert!(
        edited.deliveries.is_empty(),
        "a guest cannot answer for somebody else"
    );
    let nobody = forged.replace("mailto:bob@example.org", "mailto:nobody@example.org");
    let stranger = calendars.prepare(&bob, None, Some(&nobody)).await.unwrap();
    assert!(stranger.deliveries.is_empty() && stranger.not_notified.is_empty());
    let boss = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//x//EN\r\nBEGIN:VEVENT\r\nUID:real-1\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260601T100000Z\r\nDTEND:20260601T110000Z\r\nSUMMARY:Echt\r\nORGANIZER:mailto:alice@example.org\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:alice@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    setup
        .world
        .cloud
        .collections
        .put(
            setup.alice,
            Kind::Calendar,
            "personal",
            "real-1.ics",
            boss,
            Condition::None,
        )
        .await
        .unwrap();
    let fake_reply = calendars
        .prepare(
            &mallory,
            None,
            Some(&boss.replace(
                "ATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:alice@example.org",
                "ATTENDEE;PARTSTAT=ACCEPTED:mailto:mallory@example.org",
            )),
        )
        .await
        .unwrap();
    calendars.deliver(&fake_reply).await;
    assert!(
        !stored(&setup, setup.alice, "real-1")
            .await
            .contains("mallory@example.org"),
        "nobody adds himself to an organiser's event"
    );
}

#[sqlx::test]
async fn free_busy_follows_the_sharing_role_and_skips_free_declined_and_cancelled_events(
    db: PgPool,
) {
    let setup = setup(db).await;
    let calendars = &setup.world.cloud.calendars;
    let day_from = 1_780_272_000_000_i64;
    let day_to = day_from + 7 * 86_400_000;
    let plain = |uid: &str, extra: &str| {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260602T090000Z\r\nDTEND:20260602T100000Z\r\nSUMMARY:{uid}\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    };
    for (uid, extra) in [
        ("busy", ""),
        ("free", "TRANSP:TRANSPARENT\r\n"),
        ("gone", "STATUS:CANCELLED\r\n"),
        ("maybe", "STATUS:TENTATIVE\r\n"),
    ] {
        setup
            .world
            .cloud
            .collections
            .put(
                setup.alice,
                Kind::Calendar,
                "personal",
                &format!("{uid}.ics"),
                &plain(uid, extra),
                Condition::None,
            )
            .await
            .unwrap();
    }
    let hidden = calendars
        .busy(setup.bob, &[setup.alice], day_from, day_to)
        .await
        .unwrap();
    assert!(
        !hidden[0].is_visible && hidden[0].intervals.is_empty(),
        "nothing is shared, nothing is shown"
    );
    setup
        .world
        .cloud
        .collections
        .share_with_user(
            setup.alice,
            Kind::Calendar,
            "personal",
            setup.bob,
            acloud_core::collections::Role::Busy,
        )
        .await
        .unwrap();
    let shown = calendars
        .busy(setup.bob, &[setup.alice, setup.bob], day_from, day_to)
        .await
        .unwrap();
    assert!(shown[0].is_visible);
    let kinds: Vec<_> = shown[0]
        .intervals
        .iter()
        .map(|interval| {
            (
                interval.start_ms,
                interval.end_ms,
                format!("{:?}", interval.status),
            )
        })
        .collect();
    assert_eq!(
        kinds.len(),
        2,
        "busy and tentative of the same hour stay apart: {kinds:?}"
    );
    assert!(
        shown[1].is_visible && shown[1].intervals.is_empty(),
        "his own empty calendar"
    );
    assert!(
        calendars
            .busy(
                setup.bob,
                &[setup.alice],
                day_from,
                day_from + 500 * 86_400_000
            )
            .await
            .is_err()
    );
}
