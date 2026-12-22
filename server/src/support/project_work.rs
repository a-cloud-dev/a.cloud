use acloud_core::{Cloud, Result};

const APP: &str = "projects";

async fn is_on(cloud: &Cloud) -> Result<bool> {
    let off = cloud.instance.switched_off_apps().await?;
    Ok(off.iter().all(|app| app != APP))
}

pub async fn remind_due(cloud: &Cloud) -> Result<u64> {
    if !is_on(cloud).await? {
        return Ok(0);
    }
    cloud.projects.remind_due().await
}

pub async fn run_rules(cloud: &Cloud, issue: i64, event: &str) -> Result<usize> {
    if !is_on(cloud).await? {
        return Ok(0);
    }
    cloud.projects.apply_rules(issue, event).await
}
