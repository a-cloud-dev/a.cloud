use crate::harness::{Env, turn, uninstall};

impl Env {
    pub async fn remove(&self, plugin: &str) {
        turn(&self.cloud, plugin, false).await.unwrap();
        uninstall(&self.cloud, plugin).await.unwrap();
    }
}
