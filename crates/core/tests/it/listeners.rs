use acloud_core::Cloud;
use acloud_core::testing::rights::listening_connections;
use sqlx::PgPool;

const PROMISED: i64 = 2;

#[sqlx::test]
async fn one_server_listens_over_two_connections_however_much_it_hears(db: PgPool) {
    let data = tempfile::tempdir().expect("tempdir");
    let cloud = Cloud::with_pool(db.clone(), data.path()).expect("cloud");
    let rights = cloud.plugins.rights();
    while rights.leased_revision().is_none() {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }

    let _news = cloud.news.follow(1).await.expect("news");
    let _changes = cloud.plugin_changes.follow(0).await.expect("changes");
    let _told = cloud.plugin_changes.news().await.expect("news of apps");
    let _rooms = cloud.live_rooms.follow().await.expect("rooms");
    let (iam, access) = (&cloud.iam, &cloud.access);
    let rights = cloud.live_rooms.follow_rights(iam, access).await;
    let _rights = rights.expect("rights");
    let _events = cloud.events.subscribe("acloud_plugins_changed").await;

    let listening = listening_connections(&db).await.expect("connections");
    assert_eq!(listening, PROMISED);
}
