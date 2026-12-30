use crate::drive::{give, own_file};
use crate::harness::{Env, NOTES};
use crate::switching::{turn, uninstall};

impl Env {
    pub async fn remove(&self, plugin: &str) {
        turn(&self.cloud, plugin, false).await.unwrap();
        uninstall(&self.cloud, plugin).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_an_app_was_given_is_not_its_again_after_the_app_was_removed() {
    let env = Env::new().await;
    let mine = own_file(&env, env.ada, "mine.txt").await;
    give(&env, env.ada, mine, true).await.unwrap();

    env.remove(NOTES).await;

    let kept: i64 =
        sqlx::query_scalar("SELECT count(*) FROM plugin_file_grants WHERE plugin_id = $1")
            .bind(NOTES)
            .fetch_one(&env.cloud.db)
            .await
            .unwrap();
    assert_eq!(kept, 0);
}
