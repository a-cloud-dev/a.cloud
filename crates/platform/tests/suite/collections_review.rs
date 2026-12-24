use acloud_core::capabilities::{Invocation, Key, Principal};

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

#[tokio::test(flavor = "multi_thread")]
async fn what_does_not_fit_in_one_answer_is_named_for_later() {
    let env = Env::new().await;
    let by = person(&env, env.ada);
    let book = env.capabilities.collections(&by).await.unwrap().remove(0);
    let note = "x".repeat(300 * 1024);
    for uid in ["one", "two"] {
        let long = format!(
            "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:{uid}\r\nNOTE:{note}\r\nEND:VCARD\r\n"
        );
        env.stored(env.ada, &book.id, uid, &long).await;
    }
    let keys = ["one", "two", "unknown"].map(|uid| Key {
        collection: book.id.clone(),
        uid: uid.into(),
    });

    let answer = env.capabilities.fetched(&by, &keys).await.unwrap();

    let later: Vec<&str> = answer.rest.iter().map(|key| key.uid.as_str()).collect();
    assert_eq!(answer.items.len(), 1);
    assert_eq!(later, ["two"]);
}
