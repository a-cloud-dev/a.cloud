use std::path::PathBuf;

use laravel::config::Section;
use url::Url;

use super::CloudConfig;

const DATABASE_PORT: u16 = 5432;

#[derive(Clone, Debug, Section)]
pub struct PortsConfig {
    #[env("PLUGIN_PORTS_HOST", default = "0.0.0.0")]
    pub host: String,
    #[env("PLUGIN_TLS_CERT")]
    pub tls_cert: Option<PathBuf>,
    #[env("PLUGIN_TLS_KEY")]
    pub tls_key: Option<PathBuf>,
}

pub fn kept_ports() -> [u16; 2] {
    let config = laravel::config();
    let database = Url::parse(&config.section::<CloudConfig>().database_url)
        .ok()
        .and_then(|url| url.port());
    [config.server.port, database.unwrap_or(DATABASE_PORT)]
}
