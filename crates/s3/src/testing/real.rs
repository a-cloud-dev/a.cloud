use std::time::SystemTime;

use anyhow::Context;
use aws_sdk_s3::Client;

use crate::{S3Config, S3Limits, client};

pub struct RealStore {
    pub config: S3Config,
    client: Client,
}

impl RealStore {
    pub fn from_environment(test: &str) -> anyhow::Result<Self> {
        let given = |name: &str| {
            std::env::var(name).with_context(|| {
                format!("{name} is not set, see docs/services.md, Tests against a real S3 server")
            })
        };
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?;
        let config = S3Config {
            endpoint: given("S3_ENDPOINT")?,
            bucket: given("S3_BUCKET")?,
            region: given("S3_REGION")?,
            prefix: format!("Prüfung von a.cloud/{test} {}", now.as_nanos()),
            access_key: given("S3_ACCESS_KEY")?,
            secret_key: given("S3_SECRET_KEY")?,
            force_path_style: true,
        };
        let client = client(&config, S3Limits::default().connect);
        Ok(Self { config, client })
    }

    pub async fn objects(&self) -> anyhow::Result<Vec<String>> {
        let mut pages = self
            .client
            .list_objects_v2()
            .bucket(&self.config.bucket)
            .prefix(&self.config.prefix)
            .into_paginator()
            .send();
        let mut keys = Vec::new();
        while let Some(page) = pages.next().await {
            let page = page?;
            keys.extend(
                page.contents()
                    .iter()
                    .filter_map(|object| object.key())
                    .map(str::to_owned),
            );
        }
        Ok(keys)
    }

    pub async fn unfinished(&self) -> anyhow::Result<usize> {
        let page = self
            .client
            .list_multipart_uploads()
            .bucket(&self.config.bucket)
            .prefix(&self.config.prefix)
            .send()
            .await?;
        Ok(page.uploads().len())
    }
}
