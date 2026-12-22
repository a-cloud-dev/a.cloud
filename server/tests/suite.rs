mod account_profile;
mod accounts;
mod admin_health;
mod admin_users;
mod agents;
mod archive;
#[path = "audit/main.rs"]
mod audit;
mod backup_cli;
mod binary;
mod chat_push;
#[path = "binary_http/client.rs"]
mod client;
#[path = "component_http/main.rs"]
mod component_http;
mod compression;
mod csp;
mod deploy;
mod editing;
mod file_activity;
mod file_comments;
mod files;
mod flow;
#[path = "hardening/main.rs"]
mod hardening;
mod home;
mod iam;
mod instance_settings;
mod interface_fixes;
mod mail_addresses;
mod mail_discovery;
mod mail_domains;
mod mail_relay_admin;
mod mail_serve;
mod matrix;
#[path = "support/matrix.rs"]
mod matrix_client;
mod matrix_media;
mod matrix_rtc;
mod network_zones;
mod nextcloud;
mod office;
mod office_templates;
mod pages;
mod paging;
mod places;
mod registries;
#[path = "binary_http/running.rs"]
mod running;
mod search;
#[path = "second_factor/main.rs"]
mod second_factor;
mod sharing;
mod shell;
#[path = "sso/main.rs"]
mod sso;
mod support;
mod sweep;
mod team_folders;
mod user_deletion;
mod version_downloads;
