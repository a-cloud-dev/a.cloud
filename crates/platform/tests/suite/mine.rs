use crate::harness::{Env, NOTES};

async fn mine(env: &Env, user: i64, id: &str) -> String {
    let step: &[&str] = &["mine", NOTES, "page", id];
    env.run(NOTES, user, "main", &[step]).await.remove(0)
}

#[tokio::test(flavor = "multi_thread")]
async fn one_question_tells_everything_the_caller_may_do() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    env.notes(&[&["register", "page", "p1"]]).await;

    assert_eq!(
        mine(&env, env.ada, "p1").await,
        "ok:share,read,write,delete"
    );
    assert_eq!(mine(&env, env.bob, "p1").await, "ok:");
    assert_eq!(mine(&env, env.ada, "nothing").await, "ok:");

    env.notes(&[&["grant", "page", "p1", &bob, "write,read"]])
        .await;

    assert_eq!(mine(&env, env.bob, "p1").await, "ok:read,write");
}
