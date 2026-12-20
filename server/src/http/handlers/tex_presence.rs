use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use acloud_api::TexCollaborator;

const PRESENCE_TTL: Duration = Duration::from_secs(20);

struct Slot {
    user_id: i64,
    display_name: String,
    active_path: String,
    line: u32,
    seen_at: Instant,
}

static ROOMS: OnceLock<Mutex<HashMap<i64, Vec<Slot>>>> = OnceLock::new();

pub(super) fn heartbeat(
    project_id: i64,
    user_id: i64,
    display_name: String,
    active_path: String,
    line: u32,
) -> Vec<TexCollaborator> {
    let store = ROOMS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut rooms = store.lock().unwrap_or_else(PoisonError::into_inner);
    let now = Instant::now();
    let slots = rooms.entry(project_id).or_default();
    slots
        .retain(|slot| now.duration_since(slot.seen_at) <= PRESENCE_TTL && slot.user_id != user_id);
    slots.push(Slot {
        user_id,
        display_name,
        active_path,
        line,
        seen_at: now,
    });
    slots
        .iter()
        .map(|slot| TexCollaborator {
            user_id: slot.user_id,
            display_name: slot.display_name.clone(),
            active_path: slot.active_path.clone(),
            line: slot.line,
        })
        .collect()
}
