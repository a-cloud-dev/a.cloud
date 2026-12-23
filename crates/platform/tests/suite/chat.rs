use acloud_core::chat::{
    EncryptionPolicy, MemberChange, Membership, NewEvent, NewRoom, Notification, RoomKind,
};
use serde_json::{Value, json};

use crate::harness::{Env, NOTES, OTHER, user};
use crate::work::{claimed, listed};

const ROOM: &str = "!lunch:example.test";

struct Entry<'a> {
    id: &'a str,
    kind: &'a str,
    state_key: Option<&'a str>,
    sender: &'a str,
    content: Value,
    member: Option<(i64, Membership)>,
    notify: Option<i64>,
}

fn event<'a>(id: &'a str, sender: &'a str, kind: &'a str, content: Value) -> Entry<'a> {
    Entry {
        id,
        kind,
        state_key: None,
        sender,
        content,
        member: None,
        notify: None,
    }
}

fn said<'a>(id: &'a str, sender: &'a str, body: &str, relates: Value) -> Entry<'a> {
    let mut content = json!({ "msgtype": "m.text", "body": body });
    if !relates.is_null() {
        content["m.relates_to"] = relates;
    }
    event(id, sender, "m.room.message", content)
}

fn joined<'a>(id: &'a str, address: &'a str, user: i64) -> Entry<'a> {
    Entry {
        state_key: Some(address),
        member: Some((user, Membership::Join)),
        ..event(
            id,
            address,
            "m.room.member",
            json!({ "membership": "join" }),
        )
    }
}

async fn append(env: &Env, entries: Vec<Entry<'_>>) {
    for entry in entries {
        let mut tx = env.cloud.chat.lock_room(ROOM).await.unwrap();
        let head = tx.head().clone();
        let notifications = entry.notify.map(|user_id| Notification {
            user_id,
            highlight: false,
            thread_id: "main".into(),
        });
        tx.insert(NewEvent {
            event_id: entry.id.into(),
            event_type: entry.kind.into(),
            state_key: entry.state_key.map(str::to_owned),
            sender: entry.sender.into(),
            origin_server_ts: 1_800_000_000_000,
            depth: head.next_depth(),
            prev_event: head.head_event_id,
            auth_events: Vec::new(),
            canonical: entry.content.to_string(),
            content: entry.content,
            txn: None,
            member: entry.member.map(|(user_id, membership)| MemberChange {
                user_id,
                membership,
            }),
            redaction: None,
            notifications: notifications.into_iter().collect(),
        })
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
}

fn replies<'a>(ada: &'a str, bob: &'a str) -> Vec<Entry<'a>> {
    vec![
        event(
            "$edit",
            ada,
            "m.room.message",
            json!({ "msgtype": "m.text", "body": "* Soup at one?",
                "m.new_content": { "msgtype": "m.text", "body": "Soup at one?" },
                "m.relates_to": { "rel_type": "m.replace", "event_id": "$question" } }),
        ),
        said(
            "$answer",
            bob,
            "Yes",
            json!({ "rel_type": "m.thread", "event_id": "$question" }),
        ),
        event(
            "$like",
            bob,
            "m.reaction",
            json!({ "m.relates_to":
                { "rel_type": "m.annotation", "event_id": "$question", "key": "+1" } }),
        ),
    ]
}

async fn chat_env() -> Env {
    let env = Env::new().await;
    env.cloud
        .chat
        .ensure_server_name("https://example.test")
        .await
        .unwrap();
    let tx = env
        .cloud
        .chat
        .create_room(&NewRoom {
            room_id: ROOM.into(),
            room_version: "12".into(),
            creator_id: Some(env.ada),
            kind: RoomKind::Group,
            group_id: None,
            team_folder_id: None,
            encryption_policy: EncryptionPolicy::Allowed,
        })
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let (ada, bob) = ("@ada:example.test", "@bob:example.test");
    let mut name = event("$name", ada, "m.room.name", json!({ "name": "Lunch" }));
    name.state_key = Some("");
    let mut create = event("$create", ada, "m.room.create", json!({}));
    create.state_key = Some("");
    let mut question = said("$question", ada, "Soup at noon?", Value::Null);
    question.notify = Some(env.bob);
    append(
        &env,
        vec![
            create,
            joined("$ada", ada, env.ada),
            joined("$bob", bob, env.bob),
            name,
            question,
        ],
    )
    .await;
    append(&env, replies(ada, bob)).await;
    env
}

async fn bob_does(env: &Env, steps: &[&[&str]]) -> Vec<String> {
    env.run(NOTES, env.bob, "main", steps).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_room_is_listed_opened_read_searched_marked_and_reported_as_changed() {
    let env = chat_env().await;

    let woken = listed(&claimed(&env, i64::MAX / 2).await);
    let mut expected: Vec<String> = [NOTES, OTHER]
        .iter()
        .flat_map(|plugin| {
            [env.ada, env.bob].map(|one| format!("{plugin} chat.changed platform {one}"))
        })
        .collect();
    expected.sort();
    assert_eq!(woken, expected);

    let lines = bob_does(
        &env,
        &[
            &["rooms"],
            &["room", ROOM],
            &["timeline", ROOM, ""],
            &["timeline", ROOM, "$question"],
            &["find", "noon"],
            &["chat-changes", ""],
            &["mark", ROOM, "$question"],
            &["rooms"],
        ],
    )
    .await;

    assert_eq!(lines[0], format!("ok:{ROOM}:Lunch:1:$answer"));
    assert_eq!(lines[1], "ok:Lunch|Ada Lovelace=100+Bob=0|true");
    assert!(
        lines[2].contains("Soup at one?") && lines[2].ends_with("|true|1|+11"),
        "{}",
        lines[2]
    );
    assert!(!lines[2].contains("\"Yes\""), "{}", lines[2]);
    assert!(lines[3].contains("\"Yes\""), "{}", lines[3]);
    assert!(lines[4].contains("Soup at one?"), "{}", lines[4]);
    assert!(lines[5].contains('#'), "{}", lines[5]);
    assert_eq!(lines[7], format!("ok:{ROOM}:Lunch:0:$answer"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_room_of_others_stays_closed_and_writing_needs_the_chat_server() {
    let env = chat_env().await;
    let cleo = user(&env.cloud, "cleo", "Cleo", false).await;

    let outside = env
        .run(
            NOTES,
            cleo,
            "main",
            &[
                &["rooms"],
                &["room", ROOM],
                &["timeline", ROOM, ""],
                &["find", "noon"],
                &["say", ROOM, "hello"],
            ],
        )
        .await;
    let unwired = bob_does(&env, &[&["say", ROOM, "hello"], &["typing", ROOM]]).await;

    assert_eq!(outside[0], "ok:");
    assert!(outside[1].starts_with("err:not-found"), "{}", outside[1]);
    assert!(outside[2].starts_with("err:not-found"), "{}", outside[2]);
    assert_eq!(outside[3], "ok:");
    assert!(outside[4].starts_with("err:not-found"), "{}", outside[4]);
    assert!(unwired[0].starts_with("err:unavailable"), "{}", unwired[0]);
    assert!(unwired[1].starts_with("err:unavailable"), "{}", unwired[1]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_sees_who_is_in_a_call_and_gets_a_ticket_to_join() {
    let env = chat_env().await;
    let cleo = user(&env.cloud, "cleo", "Cleo", false).await;
    let ada = "@ada:example.test";
    let mut calling = event(
        "$calling",
        ada,
        "org.matrix.msc3401.call.member",
        json!({ "device_id": "PHONE", "expires": 1_000_000_000_000_u64 }),
    );
    calling.state_key = Some("_@ada:example.test_PHONE");
    append(&env, vec![calling]).await;

    let mine = bob_does(
        &env,
        &[
            &["calls", ROOM],
            &["call-join", ROOM],
            &["call-leave", ROOM],
        ],
    )
    .await;
    let theirs = env
        .run(
            NOTES,
            cleo,
            "main",
            &[&["calls", ROOM], &["call-join", ROOM]],
        )
        .await;

    assert_eq!(
        mine,
        [
            format!("ok:{}/PHONE", env.ada),
            "ok:32".into(),
            "ok:".into()
        ]
    );
    assert_eq!(theirs[0], "ok:");
    assert!(theirs[1].starts_with("err:not-found"), "{}", theirs[1]);
}
