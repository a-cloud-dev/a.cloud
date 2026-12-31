use std::time::Duration;

use futures_util::StreamExt;
use serde_json::Value;

use crate::component_http::live::Page;

const PATIENCE: Duration = Duration::from_secs(30);

impl Page {
    async fn block(&mut self) -> String {
        loop {
            if let Some(end) = self.unread.find("\n\n") {
                let block = self.unread[..end].to_owned();
                self.unread.drain(..end + 2);
                return block;
            }
            let next = tokio::time::timeout(PATIENCE, self.lines.next()).await;
            let bytes = next
                .expect("in time")
                .expect("an open stream")
                .expect("bytes");
            self.unread.push_str(&String::from_utf8_lossy(&bytes));
        }
    }

    pub(super) async fn loads_again(&mut self, within: Duration) -> bool {
        let found = async {
            loop {
                let block = self.block().await;
                let said: Value = serde_json::from_str(&data_of(&block)).unwrap_or_default();
                if said.get("only").is_some() {
                    return;
                }
            }
        };
        tokio::time::timeout(within, found).await.is_ok()
    }

    pub(super) async fn event(&mut self, name: &str) -> String {
        loop {
            let block = self.block().await;
            if block.lines().any(|line| line == format!("event: {name}")) {
                return data_of(&block);
            }
        }
    }

    pub(super) async fn welcomed(&mut self) -> Option<String> {
        loop {
            let block = self.block().await;
            let is = |name: &str| block.lines().any(|line| line == format!("event: {name}"));
            if is("later") {
                return None;
            }
            if is("hello") {
                return Some(data_of(&block));
            }
        }
    }

    pub(super) async fn message(&mut self, kind: &str) -> Value {
        self.any(&[kind]).await
    }

    pub(super) async fn any(&mut self, kinds: &[&str]) -> Value {
        loop {
            let block = self.block().await;
            let found: Value = serde_json::from_str(&data_of(&block)).unwrap_or_default();
            if kinds.iter().any(|kind| found["t"] == *kind) {
                return found;
            }
        }
    }

    pub(super) async fn ends(&mut self) -> bool {
        self.rest().await.is_some()
    }

    pub(super) async fn rest(&mut self) -> Option<String> {
        let mut said = std::mem::take(&mut self.unread);
        let all = async {
            while let Some(Ok(bytes)) = self.lines.next().await {
                said.push_str(&String::from_utf8_lossy(&bytes));
            }
        };
        tokio::time::timeout(PATIENCE, all).await.ok()?;
        Some(said)
    }
}

fn data_of(block: &str) -> String {
    block
        .lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .collect()
}
