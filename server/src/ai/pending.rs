use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use acloud_base::secret::random_token;
use serde_json::Value;

const TTL: Duration = Duration::from_secs(600);
const MAX_ENTRIES: usize = 512;
const MAX_PER_USER: usize = 16;

#[derive(Clone, Debug)]
pub struct PendingCall {
    pub user_id: i64,
    pub tool: String,
    pub app: String,
    pub arguments: Value,
    created: Instant,
}

static STORE: LazyLock<Mutex<HashMap<String, PendingCall>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn evict_oldest(map: &mut HashMap<String, PendingCall>, only_user: Option<i64>) {
    let oldest = map
        .iter()
        .filter(|(_, item)| only_user.is_none_or(|uid| item.user_id == uid))
        .min_by_key(|(_, item)| item.created)
        .map(|(k, _)| k.clone());
    if let Some(key) = oldest {
        map.remove(&key);
    }
}

pub fn insert(user_id: i64, tool: String, app: String, arguments: Value) -> String {
    let token = random_token(24);
    let now = Instant::now();
    let mut guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    guard.retain(|_, item| now.duration_since(item.created) < TTL);
    let user_count = guard
        .values()
        .filter(|item| item.user_id == user_id)
        .count();
    if user_count >= MAX_PER_USER {
        evict_oldest(&mut guard, Some(user_id));
    }
    if guard.len() >= MAX_ENTRIES {
        evict_oldest(&mut guard, None);
    }
    guard.insert(
        token.clone(),
        PendingCall {
            user_id,
            tool,
            app,
            arguments,
            created: now,
        },
    );
    token
}

pub fn take(user_id: i64, token: &str) -> Option<PendingCall> {
    let now = Instant::now();
    let mut guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    guard.retain(|_, item| now.duration_since(item.created) < TTL);
    let matches_user = guard.get(token).is_some_and(|item| item.user_id == user_id);
    if !matches_user {
        return None;
    }
    guard.remove(token)
}
