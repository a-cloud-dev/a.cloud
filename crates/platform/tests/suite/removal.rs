use crate::harness::Env;
use crate::switching::{turn, uninstall};

impl Env {
    pub async fn remove(&self, plugin: &str) {
        turn(&self.cloud, plugin, false).await.unwrap();
        uninstall(&self.cloud, plugin).await.unwrap();
    }
}
