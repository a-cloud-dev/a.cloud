use std::sync::atomic::{AtomicUsize, Ordering};

use acloud_store::VaultError;
use futures_util::future::BoxFuture;

use crate::Surroundings;
use crate::surroundings::{apart, inside};

#[derive(Default)]
struct Plain {
    calls: AtomicUsize,
}

impl Surroundings for Plain {
    fn spawn(&self, task: BoxFuture<'static, ()>) {
        drop(tokio::spawn(task));
    }

    fn within<'a>(&'a self, call: BoxFuture<'a, ()>) -> BoxFuture<'a, ()> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        call
    }

    fn seal(&self, _: &str) -> Result<String, VaultError> {
        Err(VaultError)
    }

    fn open(&self, _: &str) -> Result<String, VaultError> {
        Err(VaultError)
    }

    fn release(&self) {}
}

#[tokio::test]
async fn a_task_and_the_call_of_a_part_need_no_framework() {
    let around = Plain::default();

    let spawned = apart(&around, async { 7 }).await.ok();
    let called = inside(&around, async { 8 }).await;

    assert_eq!(spawned, Some(7));
    assert_eq!(called, Some(8));
    assert_eq!(around.calls.load(Ordering::Relaxed), 1);
}
