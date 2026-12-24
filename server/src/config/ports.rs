use std::path::PathBuf;

use laravel::config::Section;

#[derive(Clone, Debug, Section)]
pub struct PortsConfig {
    #[env("PLUGIN_PORTS_HOST", default = "0.0.0.0")]
    pub host: String,
    #[env("PLUGIN_TLS_CERT")]
    pub tls_cert: Option<PathBuf>,
    #[env("PLUGIN_TLS_KEY")]
    pub tls_key: Option<PathBuf>,
}

pub fn own_port() -> u16 {
    laravel::config().server.port
}
