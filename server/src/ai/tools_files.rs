use acloud_api::{AiBlock, AiEntityCard, AiImageAttachment, AiTold};
use acloud_files::Entry;
use acloud_tools::{Done, Refused, run};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value};

use crate::ai::tools::{ToolEnv, ToolOutcome};

const MAX_PHOTO: u64 = 512 * 1024;
const MOST_CARDS: usize = 5;
const MOST_PICTURES: usize = 3;
const TEXT_OF_FILES: &str = "snippet";

async fn done(env: &ToolEnv<'_>, name: &str, args: &Value) -> Result<Done, Refused> {
    let none = Map::new();
    run(&env.caller(), name, args.as_object().unwrap_or(&none)).await
}

fn items(done: &mut Done) -> Vec<Value> {
    match done.data["items"].take() {
        Value::Array(items) => items,
        _ => Vec::new(),
    }
}

fn count(items: &[Value]) -> u32 {
    u32::try_from(items.len()).unwrap_or(u32::MAX)
}

pub async fn search_suite(env: &ToolEnv<'_>, args: &Value) -> Result<ToolOutcome, Refused> {
    let mut found = done(env, "search_suite", args).await?;
    let mut hits = items(&mut found);
    for hit in hits.iter_mut().filter_map(Value::as_object_mut) {
        hit.remove(TEXT_OF_FILES);
    }
    Ok(ToolOutcome {
        told: AiTold::Hits {
            count: count(&hits),
            query: args["query"].as_str().unwrap_or("").trim().to_owned(),
        },
        blocks: hits.iter().take(MOST_CARDS).map(card).collect(),
        content: Value::Array(hits).to_string(),
        images: Vec::new(),
    })
}

fn card(hit: &Value) -> AiBlock {
    let text = |name: &str| hit[name].as_str().unwrap_or("").to_owned();
    let (kind, path) = (text("kind"), text("path"));
    AiBlock::Entity(AiEntityCard {
        href: Some(match kind.as_str() {
            "file" => format!("/files?select={}", hit["id"]),
            "plugin" => path.clone(),
            _ => "/search/results".to_owned(),
        }),
        entity_kind: kind,
        id: hit["id"].to_string(),
        title: text("title"),
        subtitle: (!path.is_empty()).then_some(path),
        status: None,
        tone: None,
        meta: Vec::new(),
        actions: Vec::new(),
    })
}

async fn picture(env: &ToolEnv<'_>, entry: &Entry) -> Option<AiImageAttachment> {
    if entry.node.size > MAX_PHOTO.cast_signed() {
        return None;
    }
    let blob = entry.node.content().ok()?;
    let bytes = env.cloud.blobs.start(blob, MAX_PHOTO).await.ok()?;
    Some(AiImageAttachment {
        label: entry.name.clone(),
        data_url: format!("data:{};base64,{}", entry.node.mime, STANDARD.encode(bytes)),
    })
}

pub async fn find_photos(env: &ToolEnv<'_>, args: &Value) -> Result<ToolOutcome, Refused> {
    let mut found = done(env, "find_photos", args).await?;
    let photos = items(&mut found);
    let mut images = Vec::new();
    for entry in &found.pictures {
        if images.len() == MOST_PICTURES {
            break;
        }
        images.extend(picture(env, entry).await);
    }
    Ok(ToolOutcome {
        told: AiTold::Photos {
            count: count(&photos),
        },
        content: Value::Array(photos).to_string(),
        images,
        blocks: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use acloud_core::testing::filing::Put;
    use acloud_core::users::NewUser;
    use acloud_core::{Cloud, CloudConfig};
    use acloud_files::blobs::{PART_BYTES, Remote};
    use acloud_files::testing::FolderStore;
    use acloud_rights::zones::{TrustContext, ZoneSnapshot};
    use serde_json::json;

    use super::{ToolEnv, find_photos};
    use crate::support::Account;

    async fn cloud_in(data: &Path, remote: Option<Remote>) -> Cloud {
        let base = std::env::var("DATABASE_URL").expect("a database");
        let config = CloudConfig {
            database_url: acloud_core::testing::empty_database(&base)
                .await
                .expect("an empty database"),
            data: data.to_owned(),
            max_connections: 4,
            app_key: "a key only of the tests".to_owned(),
        };
        Cloud::open_with(&config, remote, None)
            .await
            .expect("the cloud")
    }

    async fn alice(cloud: &Cloud) -> Account {
        let new = NewUser {
            username: "alice".to_owned(),
            display_name: "Alice".to_owned(),
            email: None,
            password: "correct horse battery".to_owned(),
            is_admin: false,
            quota_bytes: None,
        };
        let id = cloud
            .users
            .create(&acloud_core::iam::By::System("test"), new)
            .await
            .expect("a user")
            .id;
        Account::from(cloud.users.credentials(id).await.expect("credentials"))
    }

    fn trust() -> TrustContext {
        TrustContext {
            zone_id: "test".to_owned(),
            zone_label: "Test".to_owned(),
            rank: 0,
            bound_by_container: false,
        }
    }

    #[tokio::test]
    async fn a_photo_in_remote_storage_is_shown_to_the_assistant() {
        let data = tempfile::tempdir().expect("a directory");
        let remote = Remote {
            store: FolderStore::open(&data.path().join("bucket")).expect("a store"),
            copy_bytes: u64::MAX,
            part_bytes: PART_BYTES,
            parts_at_once: None,
        };
        let cloud = cloud_in(data.path(), Some(remote)).await;
        let account = alice(&cloud).await;
        let user = account.user.id;
        let bytes = futures_util::stream::iter([Ok::<_, std::io::Error>(
            bytes::Bytes::from_static(b"not really a picture"),
        )]);
        let (blob, ()) = cloud.blobs.store(bytes, None, ()).await.expect("a blob");
        let root = cloud.files().root(user).await.expect("root").node.id;
        cloud
            .files()
            .put(user, Put::new(root, "cat.png", blob))
            .await
            .expect("a file");
        let env = ToolEnv {
            account: &account,
            cloud: &cloud,
            snapshot: &ZoneSnapshot::default(),
            trust: &trust(),
        };

        let outcome = find_photos(&env, &json!({ "query": "cat" }))
            .await
            .unwrap_or_else(|refused| panic!("{}", refused.message()));

        assert_eq!(outcome.images.len(), 1);
    }
}
