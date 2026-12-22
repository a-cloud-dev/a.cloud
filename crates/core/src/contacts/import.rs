use std::collections::HashSet;

use super::service::{Changed, Contacts, parse_card};
use crate::collections::{Action, Kind, Op};
use crate::files::Condition;
use crate::secret::random_token;
use crate::{Error, Result};
use acloud_ical::Prop;
use acloud_ical::card;

pub const MAX_IMPORT_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_IMPORT_CARDS: usize = 2_000;
const MAX_FAILURES: usize = 50;

#[derive(Clone, Debug)]
pub struct ImportReport {
    pub created: usize,
    pub skipped: usize,
    pub failed: Vec<String>,
    pub changed: Option<Changed>,
}

fn blocks(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current: Option<Vec<&str>> = None;
    for line in text.lines() {
        let upper = line.trim().to_ascii_uppercase();
        if upper == "BEGIN:VCARD" {
            current = Some(Vec::new());
        }
        if let Some(lines) = current.as_mut() {
            lines.push(line);
        }
        if upper == "END:VCARD"
            && let Some(lines) = current.take()
        {
            found.push(lines.join("\r\n"));
        }
    }
    found
}

fn uri_for(uid: &str, taken: &HashSet<String>) -> String {
    let clean: String = uid
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .take(120)
        .collect();
    let base = if clean.is_empty() {
        random_token(16).to_lowercase()
    } else {
        clean
    };
    let uri = format!("{base}.vcf");
    if taken.contains(&uri) {
        format!("{base}-{}.vcf", random_token(6).to_lowercase())
    } else {
        uri
    }
}

impl Contacts {
    pub async fn import(&self, user: i64, book: &str, text: &str) -> Result<ImportReport> {
        if text.len() > MAX_IMPORT_BYTES {
            return Err(Error::invalid("body", "the file is too large"));
        }
        let cards = blocks(text);
        if cards.len() > MAX_IMPORT_CARDS {
            return Err(Error::invalid("body", "at most 2000 contacts per import"));
        }
        let target = self.target(user, book).await?;
        target.require_write()?;
        let existing = self.entries(target.owner, &target.uri).await?;
        let mut uids: HashSet<String> = existing.iter().map(|entry| entry.uid.clone()).collect();
        let mut uris: HashSet<String> = existing.iter().map(|entry| entry.uri.clone()).collect();
        let (mut ops, mut skipped, mut failed) = (Vec::new(), 0, Vec::new());
        for (number, block) in cards.iter().enumerate() {
            let outcome = prepare(block, &mut uids, &uris);
            match outcome {
                Ok(Some((uid, data))) => {
                    let uri = uri_for(&uid, &uris);
                    uris.insert(uri.clone());
                    ops.push(Op {
                        calendar: target.uri.clone(),
                        uri,
                        action: Action::Put {
                            data,
                            condition: Condition::MustNotExist,
                        },
                    });
                }
                Ok(None) => skipped += 1,
                Err(error) if failed.len() < MAX_FAILURES => {
                    failed.push(format!("contact {}: {error}", number + 1))
                }
                Err(_) => {}
            }
        }
        let created = ops.len();
        let changed = if ops.is_empty() {
            None
        } else {
            Some(self.commit(user, &target, &ops).await?)
        };
        Ok(ImportReport {
            created,
            skipped,
            failed,
            changed,
        })
    }

    pub async fn export(&self, user: i64, book: &str, only: Option<&[String]>) -> Result<String> {
        let target = self.target(user, book).await?;
        target.require_details()?;
        let rows = self
            .collections
            .search(target.owner, Kind::AddressBook, &target.uri, None)
            .await?;
        let mut out = String::new();
        for object in rows
            .iter()
            .filter(|object| only.is_none_or(|uids| uids.contains(&object.uid)))
        {
            out.push_str(object.data.trim_end());
            out.push_str("\r\n");
        }
        Ok(out)
    }
}

fn prepare(
    block: &str,
    uids: &mut HashSet<String>,
    _uris: &HashSet<String>,
) -> Result<Option<(String, String)>> {
    let mut node = parse_card(block)?;
    if card::props(&node, "FN")
        .next()
        .is_none_or(|prop| prop.value.trim().is_empty())
    {
        let fields = card::fields(&node);
        let name = [
            &fields.prefix,
            &fields.given_name,
            &fields.middle_name,
            &fields.family_name,
            &fields.suffix,
        ]
        .iter()
        .filter(|part| !part.is_empty())
        .map(|part| part.as_str())
        .collect::<Vec<_>>()
        .join(" ");
        if name.is_empty() {
            return Err(Error::invalid("fullName", "the contact has no name"));
        }
        node.replace(Prop::new("FN", &[], &acloud_ical::escape(&name)));
    }
    let given = card::props(&node, "UID")
        .next()
        .filter(|prop| !prop.value.trim().is_empty())
        .map(|prop| acloud_ical::unescape(&prop.value));
    let uid = match given {
        Some(uid) => uid,
        _ => {
            let fresh = random_token(32).to_lowercase();
            node.replace(Prop::new("UID", &[], &fresh));
            fresh
        }
    };
    if !uids.insert(uid.clone()) {
        return Ok(None);
    }
    Ok(Some((uid, node.render())))
}
