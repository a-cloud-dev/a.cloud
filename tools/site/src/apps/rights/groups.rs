use std::collections::BTreeMap;

use acloud_rights::{KNOWN_CAPABILITIES, capability_sentence};
use serde::Serialize;

use super::super::said;
use super::Asked;
use crate::config::Config;
use crate::error::{Error, Result};

const SAID_TOGETHER: [&str; 4] = ["http", "inbound", "inbound-plain", "outbound-any"];
const A_HOST_AND_A_PORT: &str = "outbound";
const FOR_UNKNOWN: &str = "others";

#[derive(Serialize)]
pub struct Right {
    title: String,
    hint: String,
}

#[derive(Serialize)]
pub struct Group {
    id: String,
    title: String,
    sign: String,
    rights: Vec<Right>,
}

#[derive(Serialize)]
pub struct Known {
    group: String,
    title: String,
    hint: String,
    is_said_together: bool,
}

struct Together<'a> {
    asked: Asked<'a>,
    resources: Vec<String>,
}

pub fn grouped(all: Vec<Asked<'_>>, config: &Config) -> Result<Vec<Group>> {
    let together = together(all);
    let groups = config.rights.iter().map(|group| {
        let names = group.of.iter().map(String::as_str);
        let named = names.flat_map(|name| {
            together
                .iter()
                .filter(move |one| one.asked.capability == name)
        });
        let unknown = together.iter().filter(|one| {
            group.id == FOR_UNKNOWN && group_of(&one.asked.capability, config).is_none()
        });
        let rights = named.chain(unknown).map(|one| described(one, config));
        made(
            &group.id,
            &group.sign,
            rights.collect::<Result<_>>()?,
            config,
        )
    });
    let groups = groups.collect::<Result<Vec<_>>>()?;
    Ok(groups
        .into_iter()
        .filter(|group| !group.rights.is_empty())
        .collect())
}

pub fn blank(config: &Config) -> Result<Vec<Group>> {
    let groups = config.rights.iter().map(|group| {
        let right = Right {
            title: String::new(),
            hint: String::new(),
        };
        made(&group.id, &group.sign, vec![right], config)
    });
    groups.collect()
}

pub fn known(config: &Config) -> Result<BTreeMap<&'static str, Known>> {
    let language = &config.settings.language;
    let all = KNOWN_CAPABILITIES.iter().map(|name| {
        let resource = if *name == A_HOST_AND_A_PORT {
            "{host}:{port}"
        } else {
            "{resource}"
        };
        let sentence = capability_sentence(name, Some(resource), language);
        let group = group_of(name, config)
            .ok_or_else(|| Error::about("site/rights.toml has no group for", name))?;
        let known = Known {
            group: group.to_owned(),
            title: sentence.title,
            hint: sentence.hint,
            is_said_together: SAID_TOGETHER.contains(name),
        };
        Ok((*name, known))
    });
    all.collect()
}

fn group_of<'a>(capability: &str, config: &'a Config) -> Option<&'a str> {
    let mut groups = config.rights.iter();
    let found = groups.find(|group| group.of.iter().any(|name| name == capability));
    found.map(|group| group.id.as_str())
}

fn made(id: &str, sign: &str, rights: Vec<Right>, config: &Config) -> Result<Group> {
    Ok(Group {
        title: config.word(&format!("may_{id}"))?,
        id: id.to_owned(),
        sign: sign.to_owned(),
        rights,
    })
}

fn together(all: Vec<Asked<'_>>) -> Vec<Together<'_>> {
    let mut found: Vec<Together<'_>> = Vec::new();
    for asked in all {
        let resource = asked.resource.clone();
        let same = found.iter_mut().find(|one| {
            SAID_TOGETHER.contains(&asked.capability.as_str())
                && one.asked.capability == asked.capability
                && one.asked.why == asked.why
        });
        match same {
            Some(one) => one.resources.extend(resource),
            None => found.push(Together {
                asked,
                resources: resource.into_iter().collect(),
            }),
        }
    }
    found
}

fn listed(resources: &[String], and: &str) -> Option<String> {
    let (last, before) = resources.split_last()?;
    if before.is_empty() {
        return Some(last.clone());
    }
    Some(format!("{} {and} {last}", before.join(", ")))
}

fn described(one: &Together<'_>, config: &Config) -> Result<Right> {
    let language = &config.settings.language;
    let resource = listed(&one.resources, &config.word("and")?);
    let sentence = capability_sentence(&one.asked.capability, resource.as_deref(), language);
    let hint = match one.asked.why.map(|why| said(why, language)) {
        Some(why) => format!("{}. {}: {why}.", sentence.hint, config.word("app_says")?),
        None => format!("{}.", sentence.hint),
    };
    Ok(Right {
        title: sentence.title,
        hint,
    })
}
