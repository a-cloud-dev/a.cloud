use acloud_files::names::{FORBIDDEN_CHARACTERS, FORBIDDEN_EXTENSIONS, FORBIDDEN_NAMES};
use laravel::config::Section;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::config::CloudConfig;
use crate::support::nextcloud::{
    CHECKSUM_TYPES, MAJOR, MICRO, MINOR, PREFERRED_CHECKSUM, VERSION_STRING, status,
};
use crate::support::ocs::Ocs;

pub async fn show(ocs: Ocs, config: Section<CloudConfig>) -> Response {
    let url = &laravel::config().app.url;
    let data = json!({
        "version": {
            "major": MAJOR,
            "minor": MINOR,
            "micro": MICRO,
            "string": VERSION_STRING,
            "edition": "",
            "extendedSupport": false,
        },
        "capabilities": {
            "core": {
                "pollinterval": 60,
                "webdav-root": "remote.php/webdav",
                "reference-api": false,
                "mod-rewrite-working": true,
                "status": status(&config.product_name),
            },
            "checksums": {
                "supportedTypes": CHECKSUM_TYPES,
                "preferredUploadType": PREFERRED_CHECKSUM,
            },
            "bruteforce": {"delay": 0, "allow-listed": false},
            "files": files(),
            "dav": {"chunking": "1.0"},
            "files_sharing": sharing(),
            "groupfolders": {"appVersion": "20.1.0", "hasGroupFolders": true},
            "theming": {
                "name": config.product_name,
                "productName": config.product_name,
                "url": url,
                "slogan": "",
                "color": "#0082c9",
                "color-text": "#ffffff",
                "color-element": "#0082c9",
                "color-element-bright": "#0082c9",
                "color-element-dark": "#0082c9",
            },
        }
    });

    ocs.ok(data)
}

fn files() -> Value {
    json!({
        "bigfilechunking": false,
        "blacklisted_files": FORBIDDEN_NAMES,
        "forbidden_filenames": FORBIDDEN_NAMES,
        "forbidden_filename_basenames": Vec::<&str>::new(),
        "forbidden_filename_characters": FORBIDDEN_CHARACTERS,
        "forbidden_filename_extensions": FORBIDDEN_EXTENSIONS,
        "comments": false,
        "undelete": true,
        "versioning": false,
        "version_labeling": false,
        "version_deletion": false,
    })
}

fn sharing() -> Value {
    json!({
        "api_enabled": true,
        "public": {
            "enabled": true,
            "password": {"enforced": false, "askForOptionalPassword": false},
            "expire_date": {"enabled": false},
            "expire_date_internal": {"enabled": false},
            "expire_date_remote": {"enabled": false},
            "multiple_links": true,
            "send_mail": false,
            "upload": false,
            "upload_files_drop": false,
            "custom_tokens": false,
        },
        "user": {"send_mail": false, "expire_date": {"enabled": false}},
        "resharing": false,
        "group_sharing": true,
        "group": {"enabled": true, "expire_date": {"enabled": false}},
        "default_permissions": 31,
        "federation": {
            "outgoing": false,
            "incoming": false,
            "expire_date": {"enabled": false},
            "expire_date_supported": {"enabled": false},
        },
        "sharee": {"query_lookup_default": false, "always_show_unique": true},
    })
}
