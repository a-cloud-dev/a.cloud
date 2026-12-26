mod support;

use acloud_core::Cloud;
use acloud_core::agents::{READ, WRITE};
use acloud_core::users::NewUser;
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, Terms};
use serde_json::json;
use sqlx::PgPool;

use support::{call, connect, put, start, text, token};

#[sqlx::test(migrations = "../core/migrations")]
async fn a_key_bound_to_a_folder_gets_nothing_outside_it(pool: PgPool) {
    let fixture = start(pool).await;
    let (cloud, user) = (&fixture.cloud, fixture.user);
    let root = cloud.files().root(user).await.unwrap().node.id;
    let docs = cloud.files().create_dir(user, root, "docs").await.unwrap();
    let docs = docs.node.id;
    let inside = put(cloud, user, docs, "open.txt", "inside").await;
    let other = cloud.files().create_dir(user, root, "other").await.unwrap();
    let other = other.node.id;
    let secret = put(cloud, user, other, "secret.txt", "hidden words").await;
    let shared = shared_with(cloud, user, "shared.txt").await.unwrap();
    let client = connect(&fixture, &token(&fixture, READ | WRITE, &[docs]).await).await;

    for file_id in [secret, shared] {
        let read = call(&client, "read_text_file", json!({"file_id": file_id})).await;
        assert_eq!(read.is_error, Some(true));
        assert!(!text(&read).contains("hidden words"));
        for (tool, arguments) in [
            ("trash_file", json!({"file_id": file_id})),
            (
                "move_file",
                json!({"file_id": file_id, "new_parent_id": docs}),
            ),
            ("list_folder", json!({"folder_id": other})),
        ] {
            let refused = call(&client, tool, arguments).await;
            assert_eq!(refused.is_error, Some(true), "{tool}");
        }
    }
    for (tool, arguments) in [
        (
            "upload_text_file",
            json!({"parent_id": other, "name": "x.txt", "content": "x"}),
        ),
        ("create_folder", json!({"parent_id": root, "name": "x"})),
        (
            "move_file",
            json!({"file_id": inside, "new_parent_id": other}),
        ),
    ] {
        let refused = call(&client, tool, arguments).await;
        assert_eq!(refused.is_error, Some(true), "{tool}");
    }
    cloud.search.index_now().await.expect("indexed");
    for tool in ["search_files", "search_suite"] {
        let found = call(&client, tool, json!({"query": "txt"})).await;
        let shown = found.structured_content.unwrap().to_string();
        assert!(shown.contains("open.txt"), "{tool}: {shown}");
        assert!(!shown.contains("secret.txt"), "{tool}");
        assert!(!shown.contains("shared.txt"), "{tool}");
    }
    let listed = client.list_all_tools().await.unwrap();
    assert!(listed.iter().all(|tool| !tool.name.contains("share")));
    assert_eq!(cloud.files().children(user, other).await.unwrap().len(), 1);
}

async fn shared_with(cloud: &Cloud, user: i64, name: &str) -> acloud_base::Result<i64> {
    let ben = cloud
        .users
        .create(
            &acloud_core::iam::By::System("test"),
            NewUser {
                username: "ben".to_owned(),
                display_name: "Ben".to_owned(),
                email: None,
                password: "correct horse battery".to_owned(),
                is_admin: false,
                quota_bytes: None,
            },
        )
        .await?
        .id;
    let root = cloud.files().root(ben).await?.node.id;
    let file = put(cloud, ben, root, name, "hidden words").await;
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: None,
    };
    cloud
        .shares()
        .create(ben, file, Grantee::Person(user), terms)
        .await?;
    Ok(file)
}
