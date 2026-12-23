use std::collections::BTreeMap;
use std::time::Duration;

use acloud_core::capabilities::{CapabilityError, Claim, Invocation, Principal, Work};
use acloud_core::collections::Kind;
use acloud_core::files::Condition;

use crate::harness::{Env, NOTES, SCOPE};

const WINDOW: (&str, &str) = ("1772323200", "1775001600");

fn event(uid: &str, title: &str, extra: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260310T090000Z\r\nDTEND:20260310T100000Z\r\nSUMMARY:{title}\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

fn card(uid: &str, name: &str, label: &str) -> String {
    format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:{name}\r\nCATEGORIES:{label}\r\nEMAIL:{uid}@example.org\r\nEND:VCARD\r\n"
    )
}

impl Env {
    pub async fn as_user(&self, user: i64, step: &[&str]) -> String {
        let call = self.invocation(NOTES, user, "main", &[step]);
        self.call(call, Duration::from_secs(30))
            .await
            .unwrap()
            .remove(0)
    }

    pub async fn done(&self, user: i64, step: &[&str]) -> String {
        let line = self.as_user(user, step).await;
        line.strip_prefix("ok:")
            .unwrap_or_else(|| panic!("{step:?} answered {line}"))
            .to_owned()
    }

    async fn own_collection(&self, user: i64, kind: &str) -> String {
        let found = self.done(user, &["cols", kind]).await;
        found.split('|').next().unwrap().to_owned()
    }

    pub async fn stored(&self, user: i64, collection: &str, uid: &str, data: &str) -> String {
        let written = self.done(user, &["put", collection, uid, data, "-"]).await;
        written.split_once('=').unwrap().1.to_owned()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stale_write_meets_a_conflict_after_a_sync_client_wrote() {
    let env = Env::new().await;
    let ada = env.ada;
    let calendar = env.own_collection(ada, "calendar").await;
    let etag = env
        .stored(ada, &calendar, "plan", &event("plan", "Planning", ""))
        .await;
    let again = env
        .as_user(
            ada,
            &["put", &calendar, "plan", &event("plan", "Twice", ""), "-"],
        )
        .await;
    assert_eq!(again, "err:conflict:changed");

    let collections = &env.cloud.collections;
    let synced = collections
        .object_by_uid(ada, Kind::Calendar, "personal", "plan")
        .await
        .unwrap();
    collections
        .put(
            ada,
            Kind::Calendar,
            "personal",
            &synced.uri,
            &event("plan", "From the phone", ""),
            Condition::EtagIs(etag.clone()),
        )
        .await
        .unwrap();

    let late = event("plan", "From the page", "");
    let lost = env
        .as_user(ada, &["put", &calendar, "plan", &late, &etag])
        .await;
    assert_eq!(lost, "err:conflict:changed");
    let removal = env
        .as_user(ada, &["remove", &calendar, "plan", &etag])
        .await;
    assert_eq!(removal, "err:conflict:changed");
    let kept = env.done(ada, &["get", &calendar, "plan"]).await;
    assert_eq!(kept, "plan|full|From the phone");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_calendar_hides_and_masks_and_revoking_ends_it_at_once() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada, env.bob);
    let calendar = env.own_collection(ada, "calendar").await;
    for (uid, class) in [
        ("open", ""),
        ("secret", "CLASS:PRIVATE\r\n"),
        ("vague", "CLASS:CONFIDENTIAL\r\n"),
    ] {
        env.stored(ada, &calendar, uid, &event(uid, uid, class))
            .await;
    }
    let person = bob.to_string();
    assert_eq!(
        env.as_user(bob, &["get", &calendar, "open"]).await,
        "err:not-found:"
    );

    let share = env.done(ada, &["grant", &calendar, &person, "edit"]).await;

    let seen = env
        .done(bob, &["between", &calendar, WINDOW.0, WINDOW.1])
        .await;
    assert!(
        seen.starts_with("open|full|open,vague|masked|Busy;"),
        "{seen}"
    );
    let listed = env
        .done(bob, &["entries", &calendar, "-", "-", "-", "10"])
        .await;
    assert_eq!(listed, "1;open;-");
    let hidden = env
        .done(bob, &["entries", &calendar, "secret", "-", "-", "10"])
        .await;
    assert_eq!(hidden, "0;;-");
    let taken = env
        .as_user(
            bob,
            &["put", &calendar, "vague", &event("vague", "Mine", ""), "-"],
        )
        .await;
    assert_eq!(taken, "err:denied:");

    env.done(ada, &["revoke", &calendar, &share]).await;
    let after = env.as_user(bob, &["get", &calendar, "open"]).await;
    assert_eq!(after, "err:not-found:");
}

#[tokio::test(flavor = "multi_thread")]
async fn contacts_are_listed_by_name_and_found_by_text_and_label() {
    let env = Env::new().await;
    let ada = env.ada;
    let book = env.own_collection(ada, "address-book").await;
    for (uid, name, label) in [
        ("c", "Carol Stone", "friends"),
        ("a", "alice Wood", "work"),
        ("b", "Bob 100%", "friends"),
    ] {
        env.stored(ada, &book, uid, &card(uid, name, label)).await;
    }

    let first = env.done(ada, &["entries", &book, "-", "-", "-", "2"]).await;
    let (shown, next) = first.rsplit_once(';').unwrap();
    assert_eq!(shown, "3;alice Wood,Bob 100%");
    let rest = env
        .done(ada, &["entries", &book, "-", "-", next, "2"])
        .await;
    assert_eq!(rest, "3;Carol Stone;-");
    let by_text = env
        .done(ada, &["entries", &book, "100%", "-", "-", "9"])
        .await;
    assert_eq!(by_text, "1;Bob 100%;-");
    let by_label = env
        .done(ada, &["entries", &book, "-", "friends", "-", "9"])
        .await;
    assert_eq!(by_label, "2;Bob 100%,Carol Stone;-");
    assert_eq!(env.done(ada, &["cats", &book]).await, "friends=2,work=1");
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_since_a_token_name_what_was_written_and_removed() {
    let env = Env::new().await;
    let ada = env.ada;
    let calendar = env.own_collection(ada, "calendar").await;
    let etag = env
        .stored(ada, &calendar, "one", &event("one", "One", ""))
        .await;
    env.stored(ada, &calendar, "two", &event("two", "Two", ""))
        .await;

    let first = env.done(ada, &["sync", &calendar, "-", "1"]).await;
    let parts: Vec<&str> = first.split(';').collect();
    assert_eq!((parts[0], parts[3]), ("one|full|One", "true"));
    let second = env.done(ada, &["sync", &calendar, parts[2], "1"]).await;
    let parts: Vec<&str> = second.split(';').collect();
    assert_eq!((parts[0], parts[3]), ("two|full|Two", "false"));
    let token = parts[2].to_owned();

    env.done(ada, &["remove", &calendar, "one", &etag]).await;
    env.stored(ada, &calendar, "three", &event("three", "Three", ""))
        .await;

    let delta = env.done(ada, &["sync", &calendar, &token, "50"]).await;
    assert!(delta.starts_with("three|full|Three;one;"), "{delta}");
    assert_eq!(
        env.as_user(ada, &["sync", &calendar, "999", "5"]).await,
        "err:invalid:unknown token"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_invitation_is_answered_and_the_organiser_sees_it() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada, env.bob);
    let calendar = env.own_collection(ada, "calendar").await;
    let people = "ORGANIZER;CN=Ada:urn:x-acloud:user:ada\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:/remote.php/dav/principals/users/bob/\r\n";
    let meeting = event("meet", "Meeting", people)
        .replace(
            "urn:x-acloud:user:ada",
            "/remote.php/dav/principals/users/ada/",
        )
        .replace("SUMMARY:", "RRULE:FREQ=YEARLY\r\nSUMMARY:");

    env.stored(ada, &calendar, "meet", &meeting).await;

    let waiting = env.done(bob, &["invitations"]).await;
    assert!(waiting.ends_with("/meet|Meeting|Ada"), "{waiting}");
    let own = waiting.split('/').next().unwrap().to_owned();
    env.done(bob, &["respond", &own, "meet", "accepted"]).await;
    assert_eq!(env.done(bob, &["invitations"]).await, "");
    let organised = env
        .cloud
        .collections
        .object_by_uid(ada, Kind::Calendar, "personal", "meet")
        .await
        .unwrap();
    assert!(
        organised
            .data
            .replace("\r\n ", "")
            .contains("PARTSTAT=ACCEPTED")
    );

    env.done(ada, &["grant", &calendar, &bob.to_string(), "busy"])
        .await;
    let busy = env
        .done(bob, &["busy", &ada.to_string(), WINDOW.0, WINDOW.1])
        .await;
    assert!(busy.starts_with("Ada Lovelace|true|"), "{busy}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_by_a_sync_client_is_announced_once_until_it_is_taken() {
    let env = Env::new().await;
    let ada = env.ada;
    let calendar = env.own_collection(ada, "calendar").await;
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_micros(),
    )
    .unwrap();
    env.capabilities.prepare_work(SCOPE, now).await.unwrap();
    for uid in ["x", "y", "z"] {
        env.cloud
            .collections
            .put(
                ada,
                Kind::Calendar,
                "personal",
                &format!("{uid}.ics"),
                &event(uid, uid, ""),
                Condition::None,
            )
            .await
            .unwrap();
    }

    let at = now + 60_000_000;
    env.capabilities.prepare_work(SCOPE, at).await.unwrap();
    let claim = Claim {
        now: at,
        running: &BTreeMap::new(),
        per_plugin: 100,
        limit: 100,
    };
    let found = env.capabilities.claim_work(SCOPE, claim).await.unwrap();

    let told: Vec<String> = found
        .iter()
        .filter(|one| one.plugin == NOTES && one.name == "collection.changed")
        .map(|one| match &one.work {
            Work::Event {
                subject_kind,
                subject_id,
                ..
            } => format!("{subject_kind} {subject_id}"),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(told, [format!("calendar {calendar}")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_makes_moves_and_removes_collections_of_their_own() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada, env.bob);
    let work = env.done(ada, &["mkcol", "calendar", "Work"]).await;
    let side = env.done(ada, &["mkcol", "calendar", "Side"]).await;
    let etag = env
        .stored(ada, &work, "trip", &event("trip", "Trip", ""))
        .await;

    env.done(ada, &["move", &work, "trip", &etag, &side]).await;

    let left = env.done(ada, &["objects", &work, "-", "10"]).await;
    assert_eq!(left, ";-");
    let there = env.done(ada, &["objects", &side, "-", "10"]).await;
    assert_eq!(there, "trip|full|Trip;-");

    env.done(ada, &["grant", &work, &bob.to_string(), "manage"])
        .await;
    assert_eq!(env.done(ada, &["shares", &work]).await, "Bob|manage");
    assert_eq!(env.done(bob, &["rename", &work, "Ours"]).await, "Ours");
    assert_eq!(env.as_user(bob, &["rmcol", &work]).await, "err:denied:");
    env.done(bob, &["leave", &work]).await;
    assert_eq!(env.done(ada, &["shares", &work]).await, "");
    env.done(ada, &["rmcol", &work]).await;
    let names = env.done(ada, &["cols", "calendar"]).await;
    assert!(!names.contains("Ours") && names.contains("Side"), "{names}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_without_a_signed_in_person_reads_nothing() {
    let env = Env::new().await;
    let invocation = Invocation {
        scope: SCOPE.into(),
        generation: env.generation,
        tenant: "main".into(),
        plugin: NOTES.into(),
        digest: String::new(),
        principal: Principal::Service(NOTES.into()),
    };

    let answer = env
        .capabilities
        .collections(&invocation, Kind::Calendar)
        .await;

    assert_eq!(answer, Err(CapabilityError::Denied));
}
