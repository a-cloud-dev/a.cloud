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
mod calendar;
mod calendar_feeds;
#[path = "calendar_sharing/main.rs"]
mod calendar_sharing;
mod calendar_undo;
mod calls;
mod calls_chat;
#[path = "support/chat.rs"]
mod chat;
mod chat_bell;
mod chat_calls;
mod chat_extras;
mod chat_push;
mod chat_rooms_admin;
mod chat_web;
#[path = "binary_http/client.rs"]
mod client;
#[path = "component_http/main.rs"]
mod component_http;
mod compression;
mod contact_birthdays;
mod contacts;
mod contacts_page;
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
mod m4_lighthouse_plugins;
mod mail_addresses;
mod mail_discovery;
mod mail_domains;
mod mail_relay_admin;
mod mail_serve;
#[path = "mail_web/main.rs"]
mod mail_web;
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
mod plugin_isolation;
mod plugins_editor_and_host_api;
mod plugins_engine_and_registry_e2e;
mod plugins_registry_sync;
mod plugins_store;
mod plugins_trust;
mod projects;
mod projects_releases;
mod projects_sprints;
mod projects_surfaces;
mod projects_workflow;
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
mod switched_off_apps;
mod team_folders;
#[path = "support/trust.rs"]
mod trust;
mod user_deletion;
mod version_downloads;
mod wiki;
mod wiki_files;
mod wiki_space;
