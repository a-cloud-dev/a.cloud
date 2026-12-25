use crate::harness::Env;

impl Env {
    pub async fn remove(&self, plugin: &str) {
        let plugins = &self.cloud.plugins;
        plugins
            .set_component_desired_enabled(plugin, false, None)
            .await
            .unwrap();
        plugins.uninstall_component(plugin, None).await.unwrap();
    }
}
