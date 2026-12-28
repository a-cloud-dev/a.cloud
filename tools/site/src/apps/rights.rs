use acloud_rights::{FREE_INTERFACES, OutgoingRight, capability_sentence, port_capability};
use serde::Serialize;

use super::files::{Hosts, Setup, Translated};
use super::said;
use crate::built::Built;
use crate::config::Config;
use crate::error::{Error, Result};

const ALWAYS_ENCRYPTED: &str = "always";

#[derive(Serialize)]
pub struct Right {
    pub title: String,
    pub hint: String,
    pub sign: String,
}

struct Asked<'a> {
    capability: String,
    resource: Option<String>,
    why: Option<&'a Translated>,
}

fn asked<'a>(capability: &str, resource: Option<String>, why: Option<&'a Translated>) -> Asked<'a> {
    Asked {
        capability: capability.to_owned(),
        resource,
        why,
    }
}

pub fn of(built: &Built, setup: &Setup, config: &Config) -> Result<Vec<Right>> {
    let scopes = built
        .scopes
        .iter()
        .filter(|scope| !FREE_INTERFACES.contains(&scope.as_str()))
        .map(|scope| asked(scope, None, None));
    let hosts = setup.fetch.hosts.iter();
    let ports = built.ports.iter().map(|port| {
        let capability = port_capability(port.encryption == ALWAYS_ENCRYPTED);
        asked(capability, Some(port.port.to_string()), None)
    });
    let signing = setup.signing.iter().map(|(name, key)| {
        let capability = if key.kind.is_some() {
            "own-signing"
        } else {
            "signing"
        };
        asked(capability, Some(name.clone()), Some(&key.why))
    });
    let serves = setup.serves.iter();
    scopes
        .chain(hosts.map(|host| asked("http", Some(host.clone()), None)))
        .chain(ports)
        .chain(signing)
        .chain(serves.map(|serve| asked("serve", Some(serve.path.clone()), Some(&serve.name))))
        .chain(outgoing(setup))
        .map(|asked| described(&asked, config))
        .collect()
}

fn outgoing(setup: &Setup) -> Vec<Asked<'_>> {
    let connects = setup.connects.values().flat_map(|section| {
        let rights: Vec<OutgoingRight> = match &section.hosts {
            Hosts::Any(_) => section
                .ports
                .iter()
                .map(|port| OutgoingRight::anywhere(*port))
                .collect(),
            Hosts::Named(hosts) => hosts
                .iter()
                .flat_map(|host| {
                    let ports = section.ports.iter();
                    ports.map(move |port| OutgoingRight::somewhere(host, *port))
                })
                .collect(),
        };
        rights
            .into_iter()
            .map(|right| asked(right.capability, right.resource, Some(&section.why)))
    });
    let lookups = setup.lookups.iter().map(|section| {
        let right = OutgoingRight::lookups();
        asked(right.capability, right.resource, Some(&section.why))
    });
    connects.chain(lookups).collect()
}

fn described(asked: &Asked<'_>, config: &Config) -> Result<Right> {
    let language = &config.settings.language;
    let sentence = capability_sentence(&asked.capability, asked.resource.as_deref(), language);
    let sign = config
        .signs_of_rights
        .get(&asked.capability)
        .ok_or_else(|| Error::about("site/rights.toml has no sign for", &asked.capability))?;
    let hint = match asked.why {
        Some(why) => format!(
            "{}. {}: {}.",
            sentence.hint,
            config.word("app_says")?,
            said(why, language)
        ),
        None => format!("{}.", sentence.hint),
    };
    Ok(Right {
        title: sentence.title,
        hint,
        sign: sign.clone(),
    })
}
