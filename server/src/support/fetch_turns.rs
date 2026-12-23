use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

const AT_ONCE: usize = 4;

static TURNS: LazyLock<Mutex<HashMap<i64, Arc<Semaphore>>>> = LazyLock::new(Mutex::default);

fn line_of(person: i64) -> Arc<Semaphore> {
    let mut turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);
    turns.retain(|_, line| Arc::strong_count(line) > 1 || line.available_permits() < AT_ONCE);
    turns
        .entry(person)
        .or_insert_with(|| Arc::new(Semaphore::new(AT_ONCE)))
        .clone()
}

pub async fn turn_of(person: i64) -> Option<OwnedSemaphorePermit> {
    line_of(person).acquire_owned().await.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn one_person_has_four_fetches_at_once_and_another_is_not_held_up() {
        let mut held = Vec::new();
        for _ in 0..AT_ONCE {
            held.push(turn_of(-1).await);
        }
        assert_eq!(line_of(-1).available_permits(), 0);
        assert!(turn_of(-2).await.is_some());
        held.clear();
        assert_eq!(line_of(-1).available_permits(), AT_ONCE);
    }
}
