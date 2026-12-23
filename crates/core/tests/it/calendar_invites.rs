use acloud_core::calendar::{Message, Prepared};
use acloud_core::collections::Kind;
use acloud_core::files::Condition;
use acloud_ical::Node;
use sqlx::PgPool;

use crate::common::{World, user, world};

pub(crate) const ALICE: &str = "mailto:alice@example.org";
pub(crate) const BOB: &str = "mailto:bob@example.org";
const EVE: &str = "mailto:eve@outside.example";

pub(crate) struct Setup {
    pub(crate) world: World,
    pub(crate) alice: i64,
    pub(crate) bob: i64,
    pub(crate) mallory: i64,
}

pub(crate) async fn email(world: &World, id: i64, address: &str) {
    sqlx::query("UPDATE users SET email = $2, email_confirmed = TRUE WHERE id = $1")
        .bind(id)
        .bind(address)
        .execute(&world.db)
        .await
        .unwrap();
}

pub(crate) async fn setup(db: PgPool) -> Setup {
    let world = world(db);
    let (alice, bob, mallory) = (
        user(&world, "alice").await,
        user(&world, "bob").await,
        user(&world, "mallory").await,
    );
    email(&world, alice, "alice@example.org").await;
    email(&world, bob, "bob@example.org").await;
    email(&world, mallory, "mallory@example.org").await;
    Setup {
        world,
        alice,
        bob,
        mallory,
    }
}

pub(crate) fn invitation(uid: &str, start: &str, organizer: &str, guests: &[&str]) -> String {
    let guests: String = guests
        .iter()
        .map(|guest| format!("ATTENDEE;PARTSTAT=NEEDS-ACTION:{guest}\r\n"))
        .collect();
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:{start}\r\nDURATION:PT1H\r\nSUMMARY:Planung\r\nORGANIZER:{organizer}\r\nATTENDEE;PARTSTAT=ACCEPTED:{organizer}\r\n{guests}END:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

pub(crate) async fn save(setup: &Setup, owner: i64, uid: &str, data: &str) -> Prepared {
    let cloud = &setup.world.cloud;
    let existing = cloud
        .collections
        .object_by_uid(owner, Kind::Calendar, "personal", uid)
        .await
        .ok();
    let writer = cloud.calendars.user_by_id(owner).await.unwrap();
    let prepared = cloud
        .calendars
        .prepare(
            &writer,
            existing.as_ref().map(|found| found.data.as_str()),
            Some(data),
        )
        .await
        .unwrap();
    let uri = existing.map_or_else(|| format!("{uid}.ics"), |found| found.uri);
    cloud
        .collections
        .put(
            owner,
            Kind::Calendar,
            "personal",
            &uri,
            prepared.text.as_deref().unwrap_or(data),
            Condition::None,
        )
        .await
        .unwrap();
    assert_eq!(cloud.calendars.deliver(&prepared).await, 0);
    prepared
}

pub(crate) async fn remove(setup: &Setup, owner: i64, uid: &str) {
    let cloud = &setup.world.cloud;
    let found = cloud
        .collections
        .object_by_uid(owner, Kind::Calendar, "personal", uid)
        .await
        .unwrap();
    let writer = cloud.calendars.user_by_id(owner).await.unwrap();
    let prepared = cloud
        .calendars
        .prepare(&writer, Some(&found.data), None)
        .await
        .unwrap();
    cloud
        .collections
        .remove(owner, Kind::Calendar, "personal", &found.uri, None)
        .await
        .unwrap();
    assert_eq!(cloud.calendars.deliver(&prepared).await, 0);
}

pub(crate) async fn stored(setup: &Setup, owner: i64, uid: &str) -> String {
    let found = setup
        .world
        .cloud
        .collections
        .object_by_uid(owner, Kind::Calendar, "personal", uid)
        .await
        .unwrap();
    found.data.replace("\r\n ", "")
}

fn parsed(data: &str) -> Node {
    acloud_ical::parse(data).unwrap()
}

pub(crate) fn status_of(data: &str, address: &str) -> String {
    let root = parsed(data);
    let event = root.nodes().find(|node| node.name == "VEVENT").unwrap();
    let guest = event.all("ATTENDEE").find(|prop| prop.value == address);
    guest
        .and_then(|prop| prop.param("PARTSTAT"))
        .unwrap_or_default()
        .to_owned()
}

pub(crate) fn answered(data: &str, address: &str, status: &str) -> String {
    let mut root = parsed(data);
    for node in root.nodes_mut().filter(|node| node.name == "VEVENT") {
        node.map_props(|prop| {
            (prop.name == "ATTENDEE" && prop.value == address)
                .then(|| prop.clone().with_param("PARTSTAT", status))
        });
    }
    root.render()
}

pub(crate) async fn answer(setup: &Setup, guest: i64, uid: &str, address: &str, status: &str) {
    let copy = stored(setup, guest, uid).await;
    save(setup, guest, uid, &answered(&copy, address, status)).await;
}

pub(crate) async fn inbox(setup: &Setup, user: i64) -> Vec<Message> {
    setup.world.cloud.calendars.inbox(user).await.unwrap()
}

async fn methods(setup: &Setup, user: i64) -> Vec<String> {
    let found = inbox(setup, user).await;
    found.into_iter().map(|message| message.method).collect()
}

#[sqlx::test]
async fn an_invitation_reaches_people_of_the_installation_and_says_who_was_not_notified(
    db: PgPool,
) {
    let setup = setup(db).await;
    let data = invitation("plan", "20260601T100000Z", ALICE, &[BOB, EVE]);
    let prepared = save(&setup, setup.alice, "plan", &data).await;
    assert_eq!(
        prepared.not_notified,
        vec!["eve@outside.example"],
        "outsiders are named, nobody pretends mail was sent"
    );
    let mine = stored(&setup, setup.alice, "plan").await;
    assert!(
        mine.contains("SCHEDULE-STATUS=1.2")
            && mine.contains("SCHEDULE-STATUS=5.1;X-ACLOUD-NOT-NOTIFIED=TRUE"),
        "{mine}"
    );
    let copy = stored(&setup, setup.bob, "plan").await;
    assert_eq!(status_of(&copy, BOB), "NEEDS-ACTION");
    assert!(copy.contains("SUMMARY:Planung"), "{copy}");
    let received = inbox(&setup, setup.bob).await;
    assert_eq!(
        (received.len(), received[0].method.as_str()),
        (1, "REQUEST")
    );
    assert!(received[0].data.contains("METHOD:REQUEST"));
    assert!(received[0].data.contains("BEGIN:VEVENT"));
    assert!(
        inbox(&setup, setup.alice).await.is_empty(),
        "the organiser gets no mail from himself"
    );
}

#[sqlx::test]
async fn answering_is_written_to_the_organisers_event_and_nothing_loops(db: PgPool) {
    let setup = setup(db).await;
    let data = invitation("plan", "20260601T100000Z", ALICE, &[BOB]);
    save(&setup, setup.alice, "plan", &data).await;

    answer(&setup, setup.bob, "plan", BOB, "ACCEPTED").await;

    let boss = stored(&setup, setup.alice, "plan").await;
    assert_eq!(status_of(&boss, BOB), "ACCEPTED");
    assert_eq!(methods(&setup, setup.alice).await, vec!["REPLY"]);
    assert_eq!(
        inbox(&setup, setup.bob).await.len(),
        1,
        "no second request came back"
    );
    answer(&setup, setup.bob, "plan", BOB, "DECLINED").await;
    let boss = stored(&setup, setup.alice, "plan").await;
    assert_eq!(status_of(&boss, BOB), "DECLINED");
}

#[sqlx::test]
async fn changes_and_cancellations_reach_participants_and_a_participant_may_only_answer(
    db: PgPool,
) {
    let setup = setup(db).await;
    let data = invitation("plan", "20260601T100000Z", ALICE, &[BOB]);
    save(&setup, setup.alice, "plan", &data).await;
    answer(&setup, setup.bob, "plan", BOB, "ACCEPTED").await;
    let alarm = "BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT5M\r\nEND:VALARM\r\nEND:VEVENT";
    let own = stored(&setup, setup.bob, "plan").await;
    save(&setup, setup.bob, "plan", &own.replace("END:VEVENT", alarm)).await;
    let guests = format!("ATTENDEE:{EVE}\r\nATTENDEE:mailto:mallory@example.org\r\nEND:VEVENT");
    let sneaky = stored(&setup, setup.bob, "plan").await;
    let sent = save(
        &setup,
        setup.bob,
        "plan",
        &sneaky.replace("END:VEVENT", &guests),
    )
    .await;
    assert!(sent.deliveries.is_empty(), "a guest cannot invite others");
    assert!(inbox(&setup, setup.mallory).await.is_empty());
    assert!(
        !stored(&setup, setup.alice, "plan")
            .await
            .contains("mallory")
    );

    let moved = stored(&setup, setup.alice, "plan")
        .await
        .replace("20260601T100000Z", "20260602T110000Z")
        .replace("SUMMARY:Planung", "SUMMARY:Verschoben");
    save(&setup, setup.alice, "plan", &moved).await;

    let copy = stored(&setup, setup.bob, "plan").await;
    assert!(copy.contains("SUMMARY:Verschoben"), "{copy}");
    assert!(copy.contains("DTSTART:20260602T110000Z"), "{copy}");
    assert_eq!(
        status_of(&copy, BOB),
        "NEEDS-ACTION",
        "a new time asks again"
    );
    assert_eq!(
        copy.matches("BEGIN:VALARM").count(),
        1,
        "his own alarm stays"
    );
    assert_eq!(methods(&setup, setup.bob).await, vec!["REQUEST", "REQUEST"]);
    remove(&setup, setup.alice, "plan").await;
    assert!(
        stored(&setup, setup.bob, "plan")
            .await
            .contains("STATUS:CANCELLED")
    );
    assert_eq!(methods(&setup, setup.bob).await[0], "CANCEL");
}
