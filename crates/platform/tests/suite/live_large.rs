use crate::harness::Env;

const MIB: usize = 1024 * 1024;

async fn room(env: &Env, page: &str) {
    env.notes(&[&["register", "page", page]]).await;
}

async fn one(env: &Env, step: &[&str]) -> String {
    env.notes(&[step]).await.remove(0)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_state_of_1_5_and_8_mib_is_seeded_and_read_back() {
    let env = Env::new().await;

    for (page, mib, is_inline) in [("one", 1, false), ("five", 5, false), ("eight", 8, false)] {
        room(&env, page).await;
        let size = (mib * MIB).to_string();

        let seeded = one(&env, &["seed-large", page, &size, "a"]).await;
        let again = one(&env, &["seed-large", page, &size, "b"]).await;
        let held = one(&env, &["read-large", page]).await;

        assert_eq!([seeded.as_str(), again.as_str()], ["ok:true", "ok:false"]);
        assert_eq!(held, format!("ok:{size} a true {is_inline}"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_small_state_comes_in_the_answer() {
    let env = Env::new().await;
    room(&env, "small").await;

    env.notes(&[&["seed", "small", "aaa"]]).await;

    assert_eq!(
        one(&env, &["read-large", "small"]).await,
        "ok:3 a true true"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_state_over_8_mib_is_refused_and_leaves_the_room_empty() {
    let env = Env::new().await;
    room(&env, "over").await;
    let size = (8 * MIB + 1).to_string();

    let refused = one(&env, &["seed-large", "over", &size, "a"]).await;

    assert!(refused.starts_with("err:invalid"), "{refused}");
    assert_eq!(
        one(&env, &["read-large", "over"]).await,
        "ok:0 - true false"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn of_two_who_seed_at_once_one_wins_whole() {
    let env = Env::new().await;
    room(&env, "race").await;
    let size = (2 * MIB).to_string();

    let first_step = ["seed-large", "race", size.as_str(), "a"];
    let second_step = ["seed-large", "race", size.as_str(), "b"];

    let (first, second) = tokio::join!(one(&env, &first_step), one(&env, &second_step));
    let held = one(&env, &["read-large", "race"]).await;

    let winner = if first == "ok:true" { "a" } else { "b" };
    assert_ne!(first, second);
    assert_eq!(held, format!("ok:{size} {winner} true false"));
}
