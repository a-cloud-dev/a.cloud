use std::time::Duration;

use acloud_core::testing::plugin_sql as stmt;

use crate::harness::{Env, NOTES};

impl Env {
    pub async fn run(
        &self,
        plugin: &str,
        user: i64,
        tenant: &str,
        steps: &[&[&str]],
    ) -> Vec<String> {
        let call = self.invocation(plugin, user, tenant, steps);
        self.call(call, Duration::from_secs(20)).await.unwrap()
    }

    pub async fn notes(&self, steps: &[&[&str]]) -> Vec<String> {
        self.run(NOTES, self.ada, "main", steps).await
    }

    pub async fn titles(&self, tenant: &str) -> String {
        let steps: &[&[&str]] = &[&["q", stmt::TITLES]];
        self.run(NOTES, self.ada, tenant, steps).await.remove(0)
    }
}
