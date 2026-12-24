use crate::harness::Env;

#[tokio::test(flavor = "multi_thread")]
async fn news_about_an_undeclared_kind_is_an_error_and_not_silence() {
    let env = Env::new().await;

    let ada = env.ada.to_string();
    let told = env
        .as_user(env.ada, &["notify", "shared", "wish/1", "", &ada])
        .await;
    let indexed = env
        .as_user(env.ada, &["index", "e1", "wish/1", "A wish"])
        .await;

    for answer in [told, indexed] {
        assert!(
            answer.contains("nobody can see `wish`: declare the resource"),
            "{answer}"
        );
    }
}
