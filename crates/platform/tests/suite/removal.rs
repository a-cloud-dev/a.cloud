use crate::harness::Env;
use acloud_core::iam::By;

impl Env {
    pub async fn remove(&self, plugin: &str) {
        let plugins = &self.cloud.plugins;
        plugins
            .installer
            .want(plugin, false, &By::System("test"))
            .await
            .unwrap();
        plugins
            .installer
            .uninstall(plugin, &By::System("test"))
            .await
            .unwrap();
    }
}
