use std::collections::BTreeMap;

use super::{Capabilities, CapabilityError, CapabilityResult, Invocation, number, numbers};
use crate::mail::{FlagOp, Flags, Mail, Role};

const PLACED: &str = include_str!("../../../sql/port/mail_placements.sql");
const MAX_SELECTED: usize = 500;
const MAX_PLACEMENTS: i64 = 5000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub threads: Vec<String>,
    pub messages: Vec<String>,
    pub mailbox: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marks {
    pub is_read: Option<bool>,
    pub is_starred: Option<bool>,
    pub add_labels: Vec<String>,
    pub remove_labels: Vec<String>,
}

impl Marks {
    fn operations(&self) -> Vec<FlagOp> {
        let chosen = |wanted: bool, labels: &[String]| Flags {
            seen: self.is_read == Some(wanted),
            flagged: self.is_starred == Some(wanted),
            keywords: labels.to_vec(),
            ..Flags::default()
        };
        [
            FlagOp::Add(chosen(true, &self.add_labels)),
            FlagOp::Remove(chosen(false, &self.remove_labels)),
        ]
        .into_iter()
        .filter(|op| match op {
            FlagOp::Add(flags) | FlagOp::Remove(flags) | FlagOp::Replace(flags) => {
                *flags != Flags::default()
            }
        })
        .collect()
    }
}

type Placed = BTreeMap<i64, Vec<i64>>;

impl Capabilities {
    async fn placed(&self, user: i64, selection: &Selection) -> CapabilityResult<Placed> {
        let threads = numbers(&selection.threads, MAX_SELECTED)?;
        let messages = numbers(&selection.messages, MAX_SELECTED)?;
        let mailbox = selection.mailbox.as_deref().map(number).transpose()?;
        let found: Vec<(i64, i64)> = sqlx::query_as(PLACED)
            .bind(user)
            .bind(threads)
            .bind(messages)
            .bind(mailbox)
            .bind(MAX_PLACEMENTS + 1)
            .fetch_all(&self.db)
            .await?;
        if i64::try_from(found.len()).unwrap_or(i64::MAX) > MAX_PLACEMENTS {
            return Err(CapabilityError::Limit(
                "at most 5000 messages at once".into(),
            ));
        }
        let mut placed = Placed::new();
        for (mailbox, uid) in found {
            placed.entry(mailbox).or_default().push(uid);
        }
        Ok(placed)
    }

    pub async fn mark_mail(
        &self,
        invocation: &Invocation,
        selection: &Selection,
        marks: &Marks,
    ) -> CapabilityResult<()> {
        let (user, mail) = self.owner(invocation).await?;
        let placed = self.placed(user, selection).await?;
        for operation in marks.operations() {
            for (mailbox, uids) in &placed {
                mail.store_flags(user, *mailbox, uids, &operation, None)
                    .await?;
            }
        }
        Ok(())
    }

    pub async fn move_mail(
        &self,
        invocation: &Invocation,
        selection: &Selection,
        target: &str,
    ) -> CapabilityResult<()> {
        let (user, mail) = self.owner(invocation).await?;
        let target = mail.mailbox(user, number(target)?).await?.id;
        let placed = self.placed(user, selection).await?;
        move_all(mail, user, &placed, target).await
    }

    pub async fn delete_mail(
        &self,
        invocation: &Invocation,
        selection: &Selection,
    ) -> CapabilityResult<()> {
        let (user, mail) = self.owner(invocation).await?;
        let trash = mail.mailbox_by_role(user, Role::Trash).await?.id;
        let mut placed = self.placed(user, selection).await?;
        if let Some(uids) = placed.remove(&trash) {
            mail.remove_messages(user, trash, &uids).await?;
        }
        move_all(mail, user, &placed, trash).await
    }
}

async fn move_all(mail: &Mail, user: i64, placed: &Placed, target: i64) -> CapabilityResult<()> {
    for (mailbox, uids) in placed.iter().filter(|(mailbox, _)| **mailbox != target) {
        mail.move_messages(user, *mailbox, uids, target).await?;
    }
    Ok(())
}
