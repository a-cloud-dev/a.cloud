use acloud_core::capabilities::{CapabilityError, Invocation, Key, Principal};
use acloud_core::collections::Kind;
use acloud_core::files::Condition;

use crate::harness::{Env, NOTES, SCOPE};

fn person(env: &Env, user: i64) -> Invocation {
    Invocation {
        scope: SCOPE.into(),
        generation: env.generation,
        tenant: "main".into(),
        plugin: NOTES.into(),
        digest: String::new(),
        principal: Principal::User(user),
    }
}

fn event(uid: &str, extra: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260310T090000Z\r\nSUMMARY:{uid}\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_window_from_the_edges_of_time_is_refused() {
    let env = Env::new().await;
    let by = person(&env, env.ada);
    let found = env
        .capabilities
        .collections(&by, Kind::Calendar)
        .await
        .unwrap();
    let ids = vec![found[0].id.clone()];

    for window in [(i64::MIN, 0), (i64::MIN, i64::MAX), (-1, i64::MAX)] {
        let answer = env.capabilities.between(&by, &ids, window, None).await;
        assert!(
            matches!(answer, Err(CapabilityError::Invalid(_))),
            "{window:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_event_is_not_even_left_for_later() {
    let env = Env::new().await;
    let by = person(&env, env.bob);
    env.cloud
        .collections
        .list(env.ada, Kind::Calendar)
        .await
        .unwrap();
    let long = format!("DESCRIPTION:{}\r\n", "x".repeat(300 * 1024));
    for (uid, extra) in [
        ("one", long.as_str()),
        ("two", long.as_str()),
        ("secret", "CLASS:PRIVATE\r\n"),
    ] {
        env.cloud
            .collections
            .put(
                env.ada,
                Kind::Calendar,
                "personal",
                &format!("{uid}.ics"),
                &event(uid, extra),
                Condition::None,
            )
            .await
            .unwrap();
    }
    let owner = person(&env, env.ada);
    let own = env
        .capabilities
        .collections(&owner, Kind::Calendar)
        .await
        .unwrap();
    env.done(
        env.ada,
        &["grant", &own[0].id, &env.bob.to_string(), "view"],
    )
    .await;
    let keys: Vec<Key> = ["one", "two", "secret"]
        .map(|uid| Key {
            collection: own[0].id.clone(),
            uid: uid.into(),
        })
        .into();

    let answer = env.capabilities.fetched(&by, &keys).await.unwrap();

    let later: Vec<&str> = answer.rest.iter().map(|key| key.uid.as_str()).collect();
    assert_eq!(answer.items.len(), 1);
    assert_eq!(later, ["two"]);
}
