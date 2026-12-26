use crate::harness::Env;

impl Env {
    pub async fn remove(&self, plugin: &str) {
        let plugins = &self.cloud.plugins;
        plugins.installer.want(plugin, false, None).await.unwrap();
        plugins.installer.uninstall(plugin, None).await.unwrap();
    }
}
