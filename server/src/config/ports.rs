use std::path::PathBuf;

use laravel::config::Section;

use super::mail::MailConfig;

#[derive(Clone, Debug, Section)]
pub struct PortsConfig {
    #[env("PLUGIN_PORTS_HOST", default = "0.0.0.0")]
    pub host: String,
    #[env("PLUGIN_TLS_CERT")]
    pub tls_cert: Option<PathBuf>,
    #[env("PLUGIN_TLS_KEY")]
    pub tls_key: Option<PathBuf>,
}

pub fn own_ports() -> [u16; 6] {
    let config = laravel::config();
    let mail = config.section::<MailConfig>();
    [
        config.server.port,
        mail.smtp_port,
        mail.submission_port,
        mail.submissions_port,
        mail.imap_port,
        mail.imaps_port,
    ]
}
