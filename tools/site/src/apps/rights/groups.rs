use acloud_rights::capability_sentence;
use serde::Serialize;

use super::super::said;
use super::Asked;
use crate::config::Config;
use crate::error::{Error, Result};

const SAID_TOGETHER: [&str; 4] = ["http", "inbound", "inbound-plain", "outbound-any"];
const ANSWERS: &str = "serve";

#[derive(Serialize)]
pub struct Right {
    pub title: String,
    pub hint: String,
    pub place: Option<String>,
}

#[derive(Serialize)]
pub struct Group {
    pub title: String,
    pub sign: String,
    pub rights: Vec<Right>,
}

struct Together<'a> {
    asked: Asked<'a>,
    resources: Vec<String>,
}

pub fn grouped(all: Vec<Asked<'_>>, config: &Config) -> Result<Vec<Group>> {
    let known = |asked: &Asked<'_>| {
        config
            .rights
            .iter()
            .any(|group| group.of.contains(&asked.capability))
    };
    if let Some(unknown) = all.iter().find(|asked| !known(asked)) {
        return Err(Error::about(
            "site/rights.toml has no group for",
            &unknown.capability,
        ));
    }
    let together = together(all);
    let mut groups = Vec::new();
    for group in &config.rights {
        let rights = group
            .of
            .iter()
            .flat_map(|name| {
                together
                    .iter()
                    .filter(move |one| one.asked.capability == *name)
            })
            .map(|one| described(one, config))
            .collect::<Result<Vec<_>>>()?;
        if !rights.is_empty() {
            groups.push(Group {
                title: config.word(&format!("may_{}", group.id))?,
                sign: group.sign.clone(),
                rights,
            });
        }
    }
    Ok(groups)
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
    let why = one.asked.why.map(|why| said(why, language));
    Ok(match why {
        Some(name) if one.asked.capability == ANSWERS => Right {
            title: name.to_owned(),
            hint: format!("{}.", sentence.hint),
            place: resource,
        },
        Some(why) => Right {
            title: sentence.title,
            hint: format!("{}. {}: {why}.", sentence.hint, config.word("app_says")?),
            place: None,
        },
        None => Right {
            title: sentence.title,
            hint: format!("{}.", sentence.hint),
            place: None,
        },
    })
}
