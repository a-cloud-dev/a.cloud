use serde_json::json;

use super::{SYNC, doors};

#[tokio::test(flavor = "multi_thread")]
async fn an_app_keeps_its_own_path_while_nextcloud_clients_are_off() {
    let doors = doors().await;
    let off = json!({
        "name": "Acme", "language": "en", "startPage": "home",
        "linksEnabled": true, "linkExpiryDays": 0, "linkPasswordRequired": false,
        "nextcloudClients": false
    });
    let (status, body) = doors.world.admin_send("PUT", "/admin/settings", off).await;
    assert_eq!(status, 302, "{body}");

    let own = doors.ask("MKCALENDAR", &format!("{SYNC}/a/"), &[]).await;
    let ours = doors.ask("PROPFIND", "/remote.php/dav/", &[]).await;

    assert_eq!(own.status, 207, "{}", own.body);
    assert_eq!(ours.status, 404, "{}", ours.body);
}
