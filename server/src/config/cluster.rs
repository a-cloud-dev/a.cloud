use std::collections::BTreeSet;
use std::sync::RwLock;

use acloud_core::servers::Work;
use acloud_people::managers::is_short_name;
use acloud_s3::S3Config;
use laravel::config::Section;

const WORK: [(Work, &[&str]); 4] = [
    (Work::Apps, &[]),
    (Work::Letters, &["plugins"]),
    (Work::Search, &["worker-search"]),
    (Work::Storage, &["worker-storage", "files"]),
];
const SMALLEST_PART: u64 = 5 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
struct RuntimeOverride {
    roles: Option<String>,
    zone: Option<String>,
}

static OVERRIDE: RwLock<RuntimeOverride> = RwLock::new(RuntimeOverride {
    roles: None,
    zone: None,
});

pub fn set_runtime_override(roles: Option<String>, zone: Option<String>) {
    if let Ok(mut guard) = OVERRIDE.write() {
        if roles.is_some() {
            guard.roles = roles;
        }
        if zone.is_some() {
            guard.zone = zone;
        }
    }
}

#[derive(Clone, Section)]
pub struct ClusterConfig {
    #[env("ACLOUD_ROLES", default = "all")]
    pub roles: String,
    #[env("ACLOUD_POOL", default = "")]
    pub pool: String,
    #[env("ACLOUD_ZONE")]
    pub zone: Option<String>,
    #[env("ACLOUD_ZONE_HEADER", default = "x-acloud-zone")]
    pub zone_header: String,
    #[env("ACLOUD_TRUST_ZONE_HEADER", default = false)]
    pub trust_zone_header: bool,
    #[env("BLOB_BACKEND", default = "local")]
    pub blob_backend: String,
    #[env("S3_ENDPOINT")]
    pub s3_endpoint: Option<String>,
    #[env("S3_ALLOW_HTTP", default = false)]
    pub s3_allow_http: bool,
    #[env("S3_BUCKET")]
    pub s3_bucket: Option<String>,
    #[env("S3_REGION", default = "us-east-1")]
    pub s3_region: String,
    #[env("S3_PREFIX", default = "")]
    pub s3_prefix: String,
    #[env("S3_ACCESS_KEY")]
    pub s3_access_key: Option<String>,
    #[env("S3_SECRET_KEY")]
    pub s3_secret_key: Option<String>,
    #[env("S3_FORCE_PATH_STYLE", default = true)]
    pub s3_force_path_style: bool,
    #[env("S3_COPY_BYTES", default = 10_737_418_240)]
    pub s3_copy_bytes: u64,
    #[env("S3_PART_BYTES", default = 67_108_864)]
    pub s3_part_bytes: u64,
    #[env("S3_PARTS_AT_ONCE")]
    pub s3_parts_at_once: Option<u32>,
    #[env("EVENT_BUS_URL")]
    pub event_bus_url: Option<String>,
}

impl ClusterConfig {
    pub fn effective_zone(&self) -> Option<String> {
        let overridden = OVERRIDE
            .read()
            .ok()
            .and_then(|guard| guard.zone.clone())
            .filter(|value| !value.trim().is_empty());
        overridden.or_else(|| self.zone.clone().filter(|value| !value.trim().is_empty()))
    }

    pub fn role_list(&self) -> Vec<String> {
        let raw = OVERRIDE
            .read()
            .ok()
            .and_then(|guard| guard.roles.clone())
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| self.roles.clone());
        let list: Vec<String> = raw
            .split(',')
            .map(|item| item.trim().to_ascii_lowercase())
            .filter(|item| !item.is_empty())
            .collect();
        if list.is_empty() {
            vec!["all".to_owned()]
        } else {
            list
        }
    }

    pub fn pool_name(&self) -> &str {
        self.pool.trim()
    }

    pub fn works_on(&self, work: Work) -> bool {
        let mut known = WORK.iter();
        let roles = known.find_map(|(one, roles)| (*one == work).then_some(*roles));
        roles.is_some_and(|roles| roles.is_empty() || self.has_any_role(roles))
    }

    pub fn work(&self) -> BTreeSet<Work> {
        let all = WORK.iter().map(|(work, _)| *work);
        all.filter(|work| self.works_on(*work)).collect()
    }

    pub fn has_role(&self, role: &str) -> bool {
        let list = self.role_list();
        list.iter().any(|entry| entry == "all" || entry == role)
    }

    pub fn has_any_role(&self, roles: &[&str]) -> bool {
        roles.iter().any(|role| self.has_role(role))
    }

    pub fn s3_config(&self) -> Option<S3Config> {
        if !self.blob_backend.eq_ignore_ascii_case("s3") {
            return None;
        }
        Some(S3Config {
            endpoint: self.s3_endpoint.clone().unwrap_or_default(),
            bucket: self.s3_bucket.clone().unwrap_or_default(),
            region: self.s3_region.clone(),
            prefix: self.s3_prefix.clone(),
            access_key: self.s3_access_key.clone().unwrap_or_default(),
            secret_key: self.s3_secret_key.clone().unwrap_or_default(),
            force_path_style: self.s3_force_path_style,
        })
    }

    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if !self.pool_name().is_empty() && !is_short_name(self.pool_name()) {
            problems.push("ACLOUD_POOL must be 1 to 48 lowercase letters, digits and -".to_owned());
        }
        let backend = self.blob_backend.to_ascii_lowercase();
        if !matches!(backend.as_str(), "local" | "local_fs" | "s3") {
            problems.push("BLOB_BACKEND must be `local` or `s3`".to_owned());
        }
        if backend == "s3" {
            for (name, value) in [
                ("S3_ENDPOINT", &self.s3_endpoint),
                ("S3_BUCKET", &self.s3_bucket),
                ("S3_ACCESS_KEY", &self.s3_access_key),
                ("S3_SECRET_KEY", &self.s3_secret_key),
            ] {
                if value.as_deref().map(str::trim).unwrap_or("").is_empty() {
                    problems.push(format!("{name} is required when BLOB_BACKEND=s3"));
                }
            }
            if !self.s3_allow_http {
                problems.extend(self.s3_endpoint.as_deref().and_then(unencrypted));
            }
            if self.s3_part_bytes < SMALLEST_PART {
                problems.push(format!("S3_PART_BYTES must be at least {SMALLEST_PART}"));
            }
            if self.s3_parts_at_once == Some(0) {
                problems.push("S3_PARTS_AT_ONCE must be at least 1".to_owned());
            }
        }
        if let Some(url) = self
            .event_bus_url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            && !["nats://", "tls://"]
                .iter()
                .any(|scheme| url.starts_with(scheme))
        {
            problems.push("EVENT_BUS_URL must start with nats:// or tls://".to_owned());
        }
        problems
    }
}

fn unencrypted(endpoint: &str) -> Option<String> {
    let is_plain = endpoint.trim().to_ascii_lowercase().starts_with("http://");
    is_plain.then(|| {
        "S3_ENDPOINT uses http, so files and signed requests cross the network in clear: \
         use https, or set S3_ALLOW_HTTP=true for a store on a network of your own"
            .to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::unencrypted;

    #[test]
    fn a_store_over_http_is_named_as_a_problem() {
        assert!(unencrypted("http://s3.example.org").is_some());
        assert!(unencrypted(" HTTP://garage:3900").is_some());
        assert!(unencrypted("https://s3.example.org").is_none());
    }
}
