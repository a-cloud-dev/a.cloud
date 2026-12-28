use std::net::IpAddr;
use std::path::PathBuf;

use ipnet::IpNet;
use laravel::config::Section;

const MAX_POOL: u32 = 1_000;

#[derive(Clone, Debug, Section)]
pub struct CloudConfig {
    #[env("DATABASE_URL", required)]
    pub database_url: String,
    #[env("DATA_DIR", required)]
    pub data_dir: PathBuf,
    #[env("EMBED_URL")]
    pub embed_url: Option<String>,
    #[env("EMBED_API_KEY")]
    pub embed_api_key: Option<String>,
    #[env("PRODUCT_NAME", default = "a.cloud")]
    pub product_name: String,
    #[env("SOURCE_URL", default = concat!("https://github.com/a-cloud-dev/a.cloud/tree/v", env!("CARGO_PKG_VERSION")).to_owned())]
    pub source_url: String,
    #[env("DB_MAX_CONNECTIONS", default = 12)]
    pub db_max_connections: u32,
    #[env("SWEEP_INTERVAL_SECONDS", seconds, default = 3600)]
    pub sweep_interval: laravel::time::ExactDuration,
    #[env("READ_APP_STORE", default = true)]
    pub reads_app_store: bool,
    #[env("TRANSFERS_PER_ACCOUNT", default = 32)]
    pub transfers_per_account: usize,
    #[env("TRANSFERS_PER_ADDRESS", default = 64)]
    pub transfers_per_address: usize,
    #[env("TRUSTED_PROXIES", separator = ",")]
    pub trusted_proxies: Vec<String>,
}

impl CloudConfig {
    pub fn trusted_networks(&self) -> Vec<IpNet> {
        self.trusted_proxies
            .iter()
            .filter_map(|entry| parse_network(entry))
            .collect()
    }

    pub fn problems(&self, app_url: &str) -> Vec<String> {
        let mut problems = Vec::new();
        if !(self.database_url.starts_with("postgres://")
            || self.database_url.starts_with("postgresql://"))
        {
            problems.push("DATABASE_URL must start with postgres://".to_owned());
        }
        if !is_origin(app_url) {
            problems.push(
                "APP_URL must look like https://cloud.example.com, without a path".to_owned(),
            );
        }
        if !(self.source_url.starts_with("https://") || self.source_url.starts_with("http://")) {
            problems.push(
                "SOURCE_URL must be the address of the source code of this server, starting with https://"
                    .to_owned(),
            );
        }
        if !(1..=MAX_POOL).contains(&self.db_max_connections) {
            problems.push(format!(
                "DB_MAX_CONNECTIONS must be a number from 1 to {MAX_POOL}"
            ));
        }
        problems.extend(
            self.trusted_proxies
                .iter()
                .filter(|entry| parse_network(entry).is_none())
                .map(|entry| format!("TRUSTED_PROXIES entry `{entry}` is not an address or a CIDR such as 10.0.0.0/8")),
        );
        problems
    }
}

fn is_origin(url: &str) -> bool {
    url.strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .is_some_and(|host| !host.is_empty() && !host.contains('/'))
}

fn parse_network(entry: &str) -> Option<IpNet> {
    let entry = entry.trim();
    entry
        .parse::<IpNet>()
        .ok()
        .or_else(|| entry.parse::<IpAddr>().ok().map(IpNet::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(proxies: &[&str], url: &str) -> CloudConfig {
        CloudConfig {
            database_url: url.to_owned(),
            data_dir: PathBuf::from("/data"),
            embed_url: None,
            embed_api_key: None,
            product_name: "a.cloud".to_owned(),
            source_url: "https://code.example.com/cloud".to_owned(),
            db_max_connections: 8,
            sweep_interval: laravel::time::ExactDuration::from(std::time::Duration::from_secs(
                3600,
            )),
            reads_app_store: true,
            transfers_per_account: 32,
            transfers_per_address: 64,
            trusted_proxies: proxies.iter().map(|entry| (*entry).to_owned()).collect(),
        }
    }

    #[test]
    fn accepts_a_valid_configuration() {
        let valid = config(&["10.0.0.0/8", "192.168.1.5"], "postgres://u@h/db");

        assert!(valid.problems("https://cloud.example.com").is_empty());
        assert_eq!(valid.trusted_networks().len(), 2);
    }

    #[test]
    fn reports_every_problem_at_once() {
        let invalid = CloudConfig {
            source_url: "ask the administrator".to_owned(),
            ..config(&["nonsense"], "mysql://x")
        };

        let problems = invalid.problems("cloud.example.com").join("\n");

        assert!(problems.contains("DATABASE_URL"));
        assert!(problems.contains("APP_URL"));
        assert!(problems.contains("SOURCE_URL"));
        assert!(problems.contains("TRUSTED_PROXIES entry `nonsense`"));
    }
}
