use std::collections::BTreeMap;
use std::time::Duration;

use acloud_core::capabilities::{CapabilityError, Claim, Invocation, Principal, Work};
use acloud_core::files::Condition;

use crate::harness::{Env, NOTES, SCOPE};

pub fn card(uid: &str, name: &str, label: &str) -> String {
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

    pub async fn own_book(&self, user: i64) -> String {
        let found = self.done(user, &["cols"]).await;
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
    let book = env.own_book(ada).await;
    let etag = env
        .stored(ada, &book, "plan", &card("plan", "Planning", "work"))
        .await;
    let again = env
        .as_user(
            ada,
            &["put", &book, "plan", &card("plan", "Twice", "work"), "-"],
        )
        .await;
    assert_eq!(again, "err:conflict:changed");

    let collections = &env.cloud.collections;
    collections
        .put(
            ada,
            "contacts",
            "plan.vcf",
            &card("plan", "From the phone", "work"),
            Condition::EtagIs(etag.clone()),
        )
        .await
        .unwrap();

    let late = card("plan", "From the page", "work");
    let lost = env
        .as_user(ada, &["put", &book, "plan", &late, &etag])
        .await;
    assert_eq!(lost, "err:conflict:changed");
    let removal = env.as_user(ada, &["remove", &book, "plan", &etag]).await;
    assert_eq!(removal, "err:conflict:changed");
    let kept = env.done(ada, &["get", &book, "plan"]).await;
    assert_eq!(kept, "plan|From the phone");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_address_book_is_read_until_the_share_is_revoked() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada, env.bob);
    let book = env.own_book(ada).await;
    env.stored(ada, &book, "carol", &card("carol", "Carol", "work"))
        .await;
    let person = bob.to_string();
    let get = ["get", book.as_str(), "carol"];
    assert_eq!(env.as_user(bob, &get).await, "err:not-found:");

    let share = env.done(ada, &["grant", &book, &person, "view"]).await;

    assert_eq!(env.done(bob, &get).await, "carol|Carol");
    let listed = env
        .done(bob, &["entries", &book, "-", "-", "-", "10"])
        .await;
    assert_eq!(listed, "1;Carol;-");
    let mine = card("dave", "Dave", "work");
    let taken = env.as_user(bob, &["put", &book, "dave", &mine, "-"]).await;
    assert_eq!(taken, "err:denied:");

    env.done(ada, &["revoke", &book, &share]).await;
    assert_eq!(env.as_user(bob, &get).await, "err:not-found:");
}

#[tokio::test(flavor = "multi_thread")]
async fn contacts_are_listed_by_name_and_found_by_text_and_label() {
    let env = Env::new().await;
    let ada = env.ada;
    let book = env.own_book(ada).await;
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
    let book = env.own_book(ada).await;
    let etag = env
        .stored(ada, &book, "one", &card("one", "One", "work"))
        .await;
    env.stored(ada, &book, "two", &card("two", "Two", "work"))
        .await;

    let first = env.done(ada, &["sync", &book, "-", "1"]).await;
    let parts: Vec<&str> = first.split(';').collect();
    assert_eq!((parts[0], parts[3]), ("one|One", "true"));
    let second = env.done(ada, &["sync", &book, parts[2], "1"]).await;
    let parts: Vec<&str> = second.split(';').collect();
    assert_eq!((parts[0], parts[3]), ("two|Two", "false"));
    let token = parts[2].to_owned();

    env.done(ada, &["remove", &book, "one", &etag]).await;
    env.stored(ada, &book, "three", &card("three", "Three", "work"))
        .await;

    let delta = env.done(ada, &["sync", &book, &token, "50"]).await;
    assert!(delta.starts_with("three|Three;one;"), "{delta}");
    assert_eq!(
        env.as_user(ada, &["sync", &book, "999", "5"]).await,
        "err:invalid:unknown token"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_by_a_sync_client_is_announced_once_until_it_is_taken() {
    let env = Env::new().await;
    let ada = env.ada;
    let book = env.own_book(ada).await;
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
                "contacts",
                &format!("{uid}.vcf"),
                &card(uid, uid, "work"),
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
    assert_eq!(told, [format!("address-book {book}")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_makes_moves_and_removes_collections_of_their_own() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada, env.bob);
    let work = env.done(ada, &["mkcol", "Work"]).await;
    let side = env.done(ada, &["mkcol", "Side"]).await;
    let etag = env
        .stored(ada, &work, "trip", &card("trip", "Trip", "work"))
        .await;

    env.done(ada, &["move", &work, "trip", &etag, &side]).await;

    let left = env.done(ada, &["objects", &work, "-", "10"]).await;
    assert_eq!(left, ";-");
    let there = env.done(ada, &["objects", &side, "-", "10"]).await;
    assert_eq!(there, "trip|Trip;-");

    env.done(ada, &["grant", &work, &bob.to_string(), "manage"])
        .await;
    assert_eq!(env.done(ada, &["shares", &work]).await, "Bob|manage");
    assert_eq!(env.done(bob, &["rename", &work, "Ours"]).await, "Ours");
    assert_eq!(env.as_user(bob, &["rmcol", &work]).await, "err:denied:");
    env.done(bob, &["leave", &work]).await;
    assert_eq!(env.done(ada, &["shares", &work]).await, "");
    env.done(ada, &["rmcol", &work]).await;
    let names = env.done(ada, &["cols"]).await;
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

    let answer = env.capabilities.collections(&invocation).await;

    assert_eq!(answer, Err(CapabilityError::Denied));
}
