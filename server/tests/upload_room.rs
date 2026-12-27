#![expect(clippy::expect_used)]

use crate::files::upload;
use crate::support;
use acloud_core::Cloud;
use acloud_core::users::UserUpdate;
use acloud_files::uploads::{Space, Upload};
use laravel::testing::prelude::*;

#[laravel::test(app = support::app)]
async fn an_upload_that_waits_for_its_end_leaves_less_room_for_other_files(app: Application) {
    let account = support::member(&app, "alice", true).await;
    let cloud = app.resolve::<Cloud>().await;
    let update = UserUpdate {
        display_name: "alice".to_owned(),
        email: None,
        is_admin: true,
        is_disabled: false,
        quota_bytes: Some(3 * 1024 * 1024),
    };
    let person = account.user.id;
    cloud
        .users
        .update(&acloud_core::iam::By::System("test"), person, &update)
        .await
        .expect("quota");
    let waiting = Upload {
        person,
        name: "waiting",
    };
    let pieces = futures_util::stream::iter([Ok::<_, std::io::Error>(vec![1_u8; 2 << 20].into())]);
    cloud.uploads.begin(waiting).await.expect("begin");
    cloud
        .uploads
        .put_chunk(waiting, "1", pieces, Space::default())
        .await
        .expect("a piece");

    let beside = upload(&app, &account, "a.bin", vec![7; 2 << 20], "").await;
    cloud.uploads.abort(waiting).await.expect("abort");
    let after = upload(&app, &account, "a.bin", vec![7; 2 << 20], "").await;

    beside.assert_status(507);
    after.assert_status(201);
}
