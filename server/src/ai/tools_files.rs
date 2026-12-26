use acloud_api::{AiBlock, AiEntityCard, AiImageAttachment};
use acloud_base::Ask;
use acloud_files::{Entry, Of, Search, View, Within, list};
use acloud_search::{Kind, Mode, Patience, Query};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::ai::tools::{ToolEnv, ToolOutcome};

const MAX_PHOTO: u64 = 512 * 1024;

pub async fn search_suite(env: &ToolEnv<'_>, args: &Value) -> Result<ToolOutcome, String> {
    let query = args["query"].as_str().unwrap_or("").trim();
    let limit = usize::try_from(args["limit"].as_i64().unwrap_or(12).clamp(1, 25)).unwrap_or(12);
    let kinds = args["kind"]
        .as_str()
        .and_then(Kind::parse)
        .map_or_else(Vec::new, |k| vec![k]);
    let asked = Query {
        text: query.to_owned(),
        kinds,
        mode: Mode::Full,
        patience: Patience::Longer,
        limit,
        offset: 0,
        after: None,
        before: None,
        within: None,
        now: acloud_base::secret::unix_now(),
    };
    let answer = env
        .cloud
        .find_in_trust(&env.acting(), &asked, (env.snapshot, env.trust))
        .await
        .map_err(|e| e.to_string())?;
    let mut hits = Vec::new();
    let mut blocks = Vec::new();
    for hit in answer.groups.into_iter().flat_map(|g| g.hits).take(limit) {
        hits.push(
            json!({"kind": hit.kind.name(), "id": hit.id, "title": hit.title, "path": hit.path}),
        );
        if blocks.len() < 5 {
            blocks.push(AiBlock::Entity(AiEntityCard {
                entity_kind: hit.kind.name().to_owned(),
                id: hit.id.to_string(),
                title: hit.title,
                subtitle: (!hit.path.is_empty()).then_some(hit.path.clone()),
                status: None,
                tone: None,
                href: Some(hit_href(hit.kind, hit.id, &hit.path)),
                meta: Vec::new(),
                actions: Vec::new(),
            }));
        }
    }
    Ok(ToolOutcome {
        summary: format!("{} Treffer für „{query}“", hits.len()),
        content: serde_json::to_string(&hits).unwrap_or_default(),
        images: Vec::new(),
        blocks,
    })
}

fn hit_href(kind: Kind, id: i64, path: &str) -> String {
    match kind {
        Kind::File => format!("/files?select={id}"),
        Kind::Plugin => path.to_owned(),
        _ => "/search/results".to_owned(),
    }
}

async fn photos(env: &ToolEnv<'_>, text: &str, most: u16) -> acloud_base::Result<Vec<Entry>> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let search = Search {
        text,
        within: Within::Everything,
        is_dir: Some(false),
        types: &["image/*".to_owned()],
    };
    let ctx = env.acting();
    let mut c = env.cloud.base.connection().await?;
    let ask = Ask::first(most);
    let page = list(&mut c, &ctx, Of::Matching(&search), &View::default(), &ask).await?;
    Ok(page.items)
}

pub async fn find_photos(env: &ToolEnv<'_>, args: &Value) -> Result<ToolOutcome, String> {
    let query = args["query"].as_str().unwrap_or("");
    let limit = u16::try_from(args["limit"].as_i64().unwrap_or(10).clamp(1, 20)).unwrap_or(10);
    let found = photos(env, query, limit).await.map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    let mut images = Vec::new();
    for entry in found {
        items.push(json!({"id": entry.node.id, "name": entry.name, "mime": entry.node.mime, "size": entry.node.size}));
        if images.len() < 3
            && entry.node.size <= MAX_PHOTO.cast_signed()
            && let Ok(blob) = entry.node.content()
            && let Ok(bytes) = env.cloud.blobs.start(blob, MAX_PHOTO).await
        {
            images.push(AiImageAttachment {
                label: entry.name.clone(),
                data_url: format!("data:{};base64,{}", entry.node.mime, STANDARD.encode(bytes)),
            });
        }
    }
    Ok(ToolOutcome {
        summary: format!("{} Fotos gefunden", items.len()),
        content: serde_json::to_string(&items).unwrap_or_default(),
        images,
        blocks: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use acloud_base::{ADMINISTER, Error};
    use acloud_core::testing::filing::Put;
    use acloud_core::users::NewUser;
    use acloud_core::{Cloud, CloudConfig};
    use acloud_files::blobs::{PART_BYTES, PARTS_AT_ONCE, Remote};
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

    async fn alice(cloud: &Cloud, is_admin: bool) -> Account {
        let new = NewUser {
            username: "alice".to_owned(),
            display_name: "Alice".to_owned(),
            email: None,
            password: "correct horse battery".to_owned(),
            is_admin,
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
            parts_at_once: PARTS_AT_ONCE,
        };
        let cloud = cloud_in(data.path(), Some(remote)).await;
        let account = alice(&cloud, false).await;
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
            .expect("photos");

        assert_eq!(outcome.images.len(), 1);
    }

    #[tokio::test]
    async fn the_assistant_of_an_administrator_does_not_administer() {
        let data = tempfile::tempdir().expect("a directory");
        let cloud = cloud_in(data.path(), None).await;
        let account = alice(&cloud, true).await;
        let env = ToolEnv {
            account: &account,
            cloud: &cloud,
            snapshot: &ZoneSnapshot::default(),
            trust: &trust(),
        };

        let mut c = cloud.base.connection().await.expect("a connection");
        let asked = env.acting().require(&mut c, ADMINISTER).await;

        assert!(matches!(asked, Err(Error::Forbidden)));
    }
}
