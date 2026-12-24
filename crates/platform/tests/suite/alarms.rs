use std::collections::BTreeMap;
use std::time::Instant;

use acloud_core::capabilities::{Alarm, Claim, Work};
use acloud_core::collections::Kind;
use acloud_core::files::Condition;
use acloud_core::users::deletion::Fate;
use acloud_platform::alarm_value;
use acloud_runtime::{Budget, Identity, Val};
use tokio_util::sync::CancellationToken;

use crate::harness::{Env, NOTES, SCOPE};

const START: i64 = 1_930_899_600;
pub(crate) const FIRES: i64 = START - 900;
const MICROS: i64 = 1_000_000;

pub(crate) fn event(uid: &str, extra: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20310101T000000Z\r\nDTSTART:20310310T090000Z\r\nDTEND:20310310T100000Z\r\nSUMMARY:{uid}\r\n{extra}BEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:r\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

pub(crate) async fn put(env: &Env, uid: &str, data: &str) {
    env.cloud
        .collections
        .put(
            env.ada,
            Kind::Calendar,
            "personal",
            &format!("{uid}.ics"),
            data,
            Condition::None,
        )
        .await
        .unwrap();
}

async fn shared_with_bob(env: &Env, role: &str) -> String {
    let id = env.done(env.ada, &["cols", "calendar"]).await;
    let id = id.split('|').next().unwrap().to_owned();
    env.done(env.ada, &["grant", &id, &env.bob.to_string(), role])
        .await;
    id
}

pub(crate) async fn delivered(env: &Env, at: i64) -> Vec<Alarm> {
    let now = at * MICROS;
    env.capabilities.prepare_work(SCOPE, now).await.unwrap();
    let claim = Claim {
        now,
        running: &BTreeMap::new(),
        per_plugin: 100,
        limit: 100,
    };
    let found = env.capabilities.claim_work(SCOPE, claim).await.unwrap();
    let mut alarms: Vec<Alarm> = found
        .into_iter()
        .filter(|one| one.plugin == NOTES)
        .filter_map(|one| match one.work {
            Work::Alarm(alarm) => Some(alarm),
            _ => None,
        })
        .collect();
    alarms.sort_by(|a, b| (&a.person, &a.uid).cmp(&(&b.person, &b.uid)));
    alarms
}

fn told(env: &Env, alarms: &[Alarm]) -> Vec<String> {
    alarms
        .iter()
        .map(|alarm| {
            let who = if alarm.person == env.ada.to_string() {
                "ada"
            } else {
                "bob"
            };
            format!("{who} {}", alarm.uid)
        })
        .collect()
}

async fn handled(env: &Env, alarm: &Alarm) -> String {
    let mut call = env.invocation(NOTES, env.ada, "main", &[]);
    call.interface = "acloud:platform/alarm-handler@1.0.0".into();
    call.function = "handle".into();
    call.args = vec![alarm_value(alarm)];
    call.caller.identity = Identity::Service(NOTES.into());
    let budget = Budget {
        timeout: std::time::Duration::from_secs(30),
        fuel: 2_000_000_000,
        value_bytes: None,
    };
    let reply = env
        .runtime
        .invoke(call, budget, CancellationToken::new())
        .await
        .unwrap();
    match reply.results.as_slice() {
        [Val::Result(Err(Some(line)))] => match line.as_ref() {
            Val::String(line) => line.clone(),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_due_alarm_reaches_the_handler_once() {
    let env = Env::new().await;
    env.done(env.ada, &["cols", "calendar"]).await;
    put(&env, "standup", &event("standup", "")).await;

    let early = env.capabilities.raise_alarms(FIRES - 1).await.unwrap();
    let first = env.capabilities.raise_alarms(FIRES + 60).await.unwrap();
    let (second, third) = tokio::join!(
        env.capabilities.raise_alarms(FIRES + 90),
        env.capabilities.raise_alarms(FIRES + 90)
    );

    assert_eq!(
        (early, first, second.unwrap(), third.unwrap()),
        (0, 1, 0, 0)
    );
    let found = delivered(&env, FIRES + 120).await;
    assert_eq!(told(&env, &found), ["ada standup"]);
    let line = handled(&env, &found[0]).await;
    let calendar = &found[0].collection;
    assert_eq!(
        line,
        format!(
            "{} {calendar}/standup standup {START} calendar {calendar}",
            env.ada
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_people_who_may_change_the_calendar_are_reminded_and_private_stays_private() {
    let env = Env::new().await;
    put(&env, "open", &event("open", "")).await;
    put(&env, "secret", &event("secret", "CLASS:PRIVATE\r\n")).await;
    let id = shared_with_bob(&env, "view").await;
    env.capabilities.raise_alarms(FIRES + 60).await.unwrap();
    let viewing = delivered(&env, FIRES + 70).await;
    assert_eq!(told(&env, &viewing), ["ada open", "ada secret"]);

    env.done(env.ada, &["grant", &id, &env.bob.to_string(), "edit"])
        .await;
    put(&env, "later", &event("later", "")).await;
    env.capabilities.raise_alarms(FIRES + 80).await.unwrap();

    let editing = delivered(&env, FIRES + 90).await;
    assert_eq!(told(&env, &editing), ["ada later", "bob later"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_alarm_is_dropped_for_whoever_lost_the_right_or_came_too_late() {
    let env = Env::new().await;
    put(&env, "open", &event("open", "")).await;
    let id = shared_with_bob(&env, "edit").await;
    assert_eq!(env.capabilities.raise_alarms(FIRES + 60).await.unwrap(), 2);

    env.done(env.ada, &["grant", &id, &env.bob.to_string(), "view"])
        .await;

    let found = delivered(&env, FIRES + 70).await;
    assert_eq!(told(&env, &found), ["ada open"]);

    put(&env, "old", &event("old", "")).await;
    env.capabilities.raise_alarms(FIRES + 80).await.unwrap();
    assert_eq!(delivered(&env, FIRES + 3_700).await, []);

    env.done(env.ada, &["grant", &id, &env.bob.to_string(), "edit"])
        .await;
    put(&env, "gone", &event("gone", "")).await;
    env.capabilities.raise_alarms(FIRES + 90).await.unwrap();
    env.cloud
        .users
        .remove(env.bob, Fate::Keep, 30)
        .await
        .unwrap();
    let left = delivered(&env, FIRES + 100).await;
    assert!(told(&env, &left).iter().all(|one| one.starts_with("ada ")));
    assert!(!left.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_alarm_missed_for_more_than_an_hour_is_never_raised() {
    let env = Env::new().await;
    env.done(env.ada, &["cols", "calendar"]).await;
    put(&env, "missed", &event("missed", "")).await;

    let found = env.capabilities.raise_alarms(FIRES + 3_600).await.unwrap();

    assert_eq!(found, 0);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run by hand"]
async fn what_ten_thousand_alarmed_events_cost_each_tick() {
    let env = Env::new().await;
    env.done(env.ada, &["cols", "calendar"]).await;
    for at in 0..10_000 {
        let rule = if at % 10 == 0 {
            "RRULE:FREQ=WEEKLY\r\n"
        } else {
            ""
        };
        let uid = format!("e{at}");
        put(&env, &uid, &event(&uid, rule)).await;
    }
    for (what, at) in [
        ("first tick", FIRES - 86_400),
        ("next tick", FIRES - 86_370),
    ] {
        let started = Instant::now();
        env.capabilities.raise_alarms(at).await.unwrap();
        println!("{what}: {:?}", started.elapsed());
    }
    let started = Instant::now();
    let raised = env.capabilities.raise_alarms(FIRES + 30).await.unwrap();
    println!("tick with {raised} alarms due: {:?}", started.elapsed());
}
