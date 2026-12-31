#![expect(clippy::unwrap_used)]

use acloud_platform::{Claim, NewJob, PlatformTransaction, Work};
use acloud_rights::{Call as Invocation, Principal};
use acloud_store::Mode;

use crate::drive::background;
use crate::harness::{Env, SCOPE};
use crate::watch::now;

fn person(env: &Env, person: i64) -> Invocation {
    Invocation {
        principal: Principal::User(person),
        ..background(env)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn work_queued_for_an_agent_stays_the_agents() {
    let env = Env::new().await;
    let by_agent = Invocation {
        agent_key: Some(7),
        ..person(&env, env.ada)
    };
    let queue = &env.capabilities.work;
    let wanted = NewJob {
        name: "digest".into(),
        input: "{}".into(),
        run_at: None,
        key: None,
    };
    let effect = queue.job(&by_agent, wanted).await.unwrap();
    queue.apply(&by_agent, &[effect]).await.unwrap();

    let running = std::collections::BTreeMap::new();
    let claim = Claim {
        by: "worker-test",
        now: now() + 1_000_000,
        running: &running,
        per_plugin: 10,
        limit: 10,
        helped: &[],
    };
    let claimed = queue.claim(SCOPE, claim).await.unwrap();
    let jobs: Vec<_> = claimed
        .iter()
        .filter(|one| matches!(one.work, Work::Job { .. }))
        .map(|one| one.agent_key)
        .collect();

    assert_eq!(jobs, [Some(7)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agents_job_leaves_the_persons_job_of_the_same_key() {
    let env = Env::new().await;
    let by_person = person(&env, env.ada);
    let by_agent = Invocation {
        agent_key: Some(7),
        ..by_person.clone()
    };
    let queue = &env.capabilities.work;
    for (by, input) in [(&by_person, "1"), (&by_agent, "2"), (&by_agent, "3")] {
        let wanted = NewJob {
            name: "digest".into(),
            input: input.into(),
            run_at: None,
            key: Some("week".into()),
        };
        let effect = queue.job(by, wanted).await.unwrap();
        queue.apply(by, &[effect]).await.unwrap();
    }

    let running = std::collections::BTreeMap::new();
    let claim = Claim {
        by: "worker-test",
        now: now() + 1_000_000,
        running: &running,
        per_plugin: 10,
        limit: 10,
        helped: &[],
    };
    let claimed = queue.claim(SCOPE, claim).await.unwrap();
    let mut jobs: Vec<_> = claimed
        .iter()
        .filter_map(|one| match &one.work {
            Work::Job { input } => Some((input.clone(), one.agent_key)),
            _ => None,
        })
        .collect();
    jobs.sort();

    assert_eq!(jobs, [("1".to_owned(), None), ("3".to_owned(), Some(7))]);
}

async fn planned(queue: &mut PlatformTransaction) {
    let wanted = NewJob {
        name: "digest".into(),
        input: "1".into(),
        run_at: None,
        key: Some("month".into()),
    };
    queue.enqueue(wanted).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancel_reaches_only_the_job_of_the_one_who_cancels() {
    let env = Env::new().await;
    let by_person = person(&env, env.ada);
    let by_agent = Invocation {
        agent_key: Some(7),
        ..by_person.clone()
    };
    let session = |by: &Invocation| {
        let sql = env.sql.session(&by.plugin, &by.tenant, Mode::Write);
        PlatformTransaction::new(env.capabilities.clone(), by.clone(), sql)
    };
    let (mut person, mut agent) = (session(&by_person), session(&by_agent));

    planned(&mut person).await;
    let none_of_the_agents = agent.cancel("digest", "month").await.unwrap();
    planned(&mut agent).await;
    let theirs = agent.cancel("digest", "month").await.unwrap();
    let still_the_persons = person.cancel("digest", "month").await.unwrap();
    planned(&mut agent).await;
    let none_of_the_persons = person.cancel("digest", "month").await.unwrap();
    let kept = agent.cancel("digest", "month").await.unwrap();

    assert_eq!((none_of_the_agents, theirs), (false, true));
    assert!(still_the_persons);
    assert_eq!((none_of_the_persons, kept), (false, true));
}
