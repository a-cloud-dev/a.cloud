use std::collections::{BTreeMap, BTreeSet};

use crate::error::{PluginError, Result};
use crate::ids::valid_name;
use crate::manifest::PluginManifest;
use crate::manifest_sections::{
    ConnectSection, Hosts, JobSection, PortSection, ServerSection, SigningSection,
    SubscriptionSection, WebhookSection,
};

use super::provided_sections::{are_events, are_provided, is_field_interface};

const PLATFORM: &str = "platform";
const MAX_ENTRIES: usize = 64;
const MAX_HOSTS: usize = 32;
const MAX_PORTS: usize = 16;
pub const KEPT_PORTS: [u16; 4] = [22, 80, 443, 5432];
const MAX_TEXT: usize = 500;

pub(super) fn require_sound(manifest: &PluginManifest) -> Result<()> {
    let hosts = &manifest.capabilities.http;
    require(
        hosts.len() <= MAX_HOSTS && hosts.iter().all(|host| is_host(host)),
        "capabilities.http lists host names such as api.example.org",
    )?;
    require(
        are_subscriptions(&manifest.subscriptions),
        "subscriptions need a unique source and name",
    )?;
    require(
        are_provided(&manifest.provides),
        "provides needs a unique interface such as acme:stock/goods, its functions in reads or changes, and a title and text in English",
    )?;
    require(
        are_events(&manifest.events, &manifest.provides),
        "events need a unique name, a subject kind, one sentence in English and, if they name an interface, one listed in provides",
    )?;
    require(
        are_jobs(&manifest.jobs),
        "jobs need unique names and at most one of every = \"15m\" or daily = \"03:00\"",
    )?;
    require_reach(manifest)?;
    require(
        are_reads_all(manifest),
        "reads_all needs acloud:platform/files, at most 16 types such as \"application/pdf\" or \"image/*\", and why in English",
    )?;
    require(
        are_peers(&manifest.id, &manifest.peers.optional),
        "peers.optional lists other plugins or interfaces",
    )?;
    require(
        are_peers(&manifest.id, &manifest.peers.listens),
        "peers.listens lists other plugins",
    )?;
    require(
        are_heard(manifest),
        "every plugin a subscription names stands in peers.listens or peers.optional",
    )?;
    require(
        are_secrets(&manifest.secrets),
        "secrets need a name of a-z 0-9 _ - and a label",
    )?;
    require(
        are_servers(&manifest.servers),
        "servers need a name of a-z 0-9 _ - and why in English",
    )?;
    require(
        are_signing(&manifest.signing),
        "signing keys need a name of a-z 0-9 _ - and why in English",
    )?;
    require(
        are_webhooks(&manifest.webhooks),
        "webhooks need a title in English and a signature in a header",
    )?;
    require(
        are_notifications(&manifest.notifications),
        "notifications need English and the same gaps in every language",
    )
}

fn require_reach(manifest: &PluginManifest) -> Result<()> {
    require(
        are_ports(&manifest.ports),
        "ports need a unique name of a-z 0-9 _ -, a unique port from 1 to 65535 and an encryption; 22, 80, 443 and 5432 belong to the server",
    )?;
    require(
        manifest.workers.len() <= MAX_PORTS
            && are_distinct(manifest.workers.iter().map(|one| &one.name))
            && manifest
                .workers
                .iter()
                .all(|one| is_word(&one.name, 40, b"_-")),
        "workers need unique names of a-z 0-9 _ -",
    )?;
    require(
        are_connects(&manifest.connects),
        "connects need a name of a-z 0-9 _ -, ports from 1 to 65535, hosts = \"any\" or a list such as [\"*.example.org\"], and why in English",
    )?;
    require(
        manifest
            .lookups
            .as_ref()
            .is_none_or(|one| are_translations(&one.why)),
        "lookups need why in English",
    )
}

const FILES: &str = "acloud:platform/files";
const MAX_KINDS_READ: usize = 16;
const WHOLE_FAMILIES: [&str; 3] = ["image", "video", "audio"];
const NOT_KINDS: [&str; 2] = ["application/octet-stream", "httpd/unix-directory"];

fn is_kind(kind: &str) -> bool {
    let is_word_of = |part: &str| is_word(part, 80, b"+.-");
    match kind.split_once('/') {
        Some((family, "*")) => WHOLE_FAMILIES.contains(&family),
        Some((family, subtype)) => {
            is_word_of(family) && is_word_of(subtype) && !NOT_KINDS.contains(&kind)
        }
        None => false,
    }
}

fn are_reads_all(manifest: &PluginManifest) -> bool {
    let kinds: Vec<&String> = manifest
        .reads_all
        .iter()
        .flat_map(|section| &section.kinds)
        .collect();
    let has_files = manifest
        .capabilities
        .scopes
        .iter()
        .any(|scope| scope == FILES);
    manifest.reads_all.is_empty()
        || has_files
            && kinds.len() <= MAX_KINDS_READ
            && are_distinct(kinds.iter())
            && kinds.iter().all(|kind| is_kind(kind))
            && manifest
                .reads_all
                .iter()
                .all(|one| !one.kinds.is_empty() && are_translations(&one.why))
}

fn require(is_sound: bool, reason: &str) -> Result<()> {
    if is_sound {
        Ok(())
    } else {
        Err(PluginError::InvalidManifest(reason.to_owned()))
    }
}

pub(super) fn is_word(text: &str, limit: usize, marks: &[u8]) -> bool {
    (1..=limit).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || marks.contains(&b))
}

fn is_host(host: &str) -> bool {
    host.len() <= 253 && host.contains('.') && host.split('.').all(|part| is_word(part, 63, b"-"))
}

pub(super) fn are_distinct<T: Ord>(found: impl ExactSizeIterator<Item = T>) -> bool {
    let count = found.len();
    count <= MAX_ENTRIES && found.collect::<BTreeSet<T>>().len() == count
}

fn are_subscriptions(found: &[SubscriptionSection]) -> bool {
    are_distinct(found.iter().map(|one| (&one.source, &one.name)))
        && found
            .iter()
            .all(|one| is_party(&one.source) && is_word(&one.name, 64, b"._-"))
}

fn is_party(name: &str) -> bool {
    valid_name(name) || is_field_interface(name)
}

fn is_interval(text: &str) -> bool {
    let number = text.strip_suffix(['m', 'h', 'd']);
    number.is_some_and(|digits| {
        digits.bytes().all(|b| b.is_ascii_digit())
            && digits.parse::<u16>().is_ok_and(|count| count > 0)
    })
}

fn is_time(text: &str) -> bool {
    let below = |part: &str, limit: u8| {
        part.len() == 2
            && part.bytes().all(|b| b.is_ascii_digit())
            && part.parse::<u8>().is_ok_and(|n| n < limit)
    };
    text.split_once(':')
        .is_some_and(|(hour, minute)| below(hour, 24) && below(minute, 60))
}

fn is_schedule(job: &JobSection) -> bool {
    match (&job.every, &job.daily) {
        (None, None) => true,
        (Some(every), None) => is_interval(every),
        (None, Some(daily)) => is_time(daily),
        (Some(_), Some(_)) => false,
    }
}

fn are_jobs(found: &[JobSection]) -> bool {
    are_distinct(found.iter().map(|job| &job.name))
        && found
            .iter()
            .all(|job| is_word(&job.name, 64, b"._-") && is_schedule(job))
}

fn are_ports(found: &[PortSection]) -> bool {
    found.len() <= MAX_PORTS
        && are_distinct(found.iter().map(|one| &one.name))
        && are_distinct(found.iter().map(|one| one.port))
        && found.iter().all(|one| {
            is_word(&one.name, 40, b"_-") && one.port > 0 && !KEPT_PORTS.contains(&one.port)
        })
}

fn is_reach(hosts: &Hosts) -> bool {
    match hosts {
        Hosts::Any(_) => true,
        Hosts::These(found) => {
            (1..=MAX_HOSTS).contains(&found.len())
                && are_distinct(found.iter())
                && found
                    .iter()
                    .all(|host| is_host(host.strip_prefix("*.").unwrap_or(host)))
        }
    }
}

fn are_connects(found: &BTreeMap<String, ConnectSection>) -> bool {
    found.len() <= MAX_PORTS
        && found.iter().all(|(name, one)| {
            is_word(name, 40, b"_-")
                && (1..=MAX_PORTS).contains(&one.ports.len())
                && are_distinct(one.ports.iter())
                && !one.ports.contains(&0)
                && is_reach(&one.hosts)
                && are_translations(&one.why)
        })
}

fn are_peers(own: &str, found: &[String]) -> bool {
    are_distinct(found.iter()) && found.iter().all(|peer| is_party(peer) && peer != own)
}

fn are_heard(manifest: &PluginManifest) -> bool {
    let peers = &manifest.peers;
    manifest.subscriptions.iter().all(|one| {
        let source = &one.source;
        source == PLATFORM
            || is_field_interface(source)
            || source == &manifest.id
            || peers.listens.contains(source)
            || peers.optional.contains(source)
    })
}

fn is_text(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= MAX_TEXT
}

fn are_secrets(found: &BTreeMap<String, String>) -> bool {
    found.len() <= MAX_ENTRIES
        && found
            .iter()
            .all(|(name, label)| is_word(name, 40, b"_-") && is_text(label))
}

fn are_servers(found: &BTreeMap<String, ServerSection>) -> bool {
    found.len() <= MAX_ENTRIES
        && found
            .iter()
            .all(|(name, server)| is_word(name, 40, b"_-") && are_translations(&server.why))
}

fn are_signing(found: &BTreeMap<String, SigningSection>) -> bool {
    found.len() <= MAX_ENTRIES
        && found
            .iter()
            .all(|(name, key)| is_word(name, 40, b"_-") && are_translations(&key.why))
}

fn are_webhooks(found: &BTreeMap<String, WebhookSection>) -> bool {
    found.len() <= MAX_ENTRIES
        && found.iter().all(|(name, hook)| {
            let header = hook.signature.header.to_ascii_lowercase();
            is_word(name, 40, b"_-") && are_translations(&hook.title) && is_word(&header, 64, b"-")
        })
}

fn gaps(text: &str) -> BTreeSet<&str> {
    text.split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}').map(|(gap, _)| gap))
        .collect()
}

pub(super) fn are_translations(texts: &BTreeMap<String, String>) -> bool {
    texts.get("en").is_some_and(|english| {
        texts
            .values()
            .all(|text| is_text(text) && gaps(text) == gaps(english))
    })
}

fn are_notifications(found: &BTreeMap<String, BTreeMap<String, String>>) -> bool {
    found.len() <= MAX_ENTRIES
        && found
            .iter()
            .all(|(kind, texts)| is_word(kind, 40, b"_-") && are_translations(texts))
}

#[cfg(test)]
mod tests {
    use super::require_sound;
    use crate::manifest::PluginManifest;

    fn reading(kinds: &str, scopes: &str) -> PluginManifest {
        toml::from_str(&format!(
            "id = 'forms'\nname = 'Forms'\nversion = '2.0.0'\nruntime = 'component'\n\
             entry = 'component.wasm'\n[capabilities]\nscopes = {scopes}\n\
             [[reads_all]]\nkinds = {kinds}\nwhy = {{ en = 'Shows them' }}\n"
        ))
        .unwrap()
    }

    #[test]
    fn only_narrow_kinds_of_files_can_be_read_as_a_whole() {
        let files = "['acloud:platform/files']";
        let sound = |kinds: &str, scopes: &str| require_sound(&reading(kinds, scopes)).is_ok();

        assert!(sound("['application/pdf', 'image/*']", files));
        for kinds in [
            "['*/*']",
            "['application/*']",
            "['text/*']",
            "['application/octet-stream']",
            "['httpd/unix-directory']",
            "['pdf']",
            "[]",
            "['image/png', 'image/png']",
        ] {
            assert!(!sound(kinds, files), "{kinds}");
        }
        assert!(!sound("['application/pdf']", "[]"));
    }
}
