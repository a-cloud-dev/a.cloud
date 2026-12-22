use super::{Capabilities, CapabilityError, CapabilityResult, Invocation, number};
use crate::mail::{NewRule, Vacation};

const CLEAR_RULES: &str = "DELETE FROM mail_rules WHERE user_id = $1";
const ADD_RULE: &str = "INSERT INTO mail_rules
    (user_id, position, field, contains, action, target_id, is_enabled)
    VALUES ($1, $2, $3, $4, $5, $6, $7)";
const OWN_MAILBOXES: &str =
    "SELECT count(*) FROM mail_mailboxes WHERE user_id = $1 AND id = ANY($2)";
const SIGNATURE: &str = "SELECT signature FROM mail_settings WHERE user_id = $1";
const SET_SIGNATURE: &str = "INSERT INTO mail_settings (user_id, signature) VALUES ($1, $2)
    ON CONFLICT (user_id) DO UPDATE SET signature = excluded.signature";

const MAX_RULES: usize = 100;
const MAX_CONTAINS: usize = 200;
const MAX_SIGNATURE: usize = 4000;
const MAX_VACATION: usize = 4000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailAction {
    Move(String),
    MarkRead,
    Star,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailRule {
    pub field: String,
    pub contains: String,
    pub action: MailAction,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailVacation {
    pub enabled: bool,
    pub subject: String,
    pub text: String,
    pub start: Option<i64>,
    pub end: Option<i64>,
}

fn stored(rule: &MailRule) -> CapabilityResult<NewRule> {
    let contains = rule.contains.trim();
    if contains.is_empty() || contains.chars().count() > MAX_CONTAINS {
        return Err(CapabilityError::Invalid(
            "a rule looks for 1 to 200 characters".into(),
        ));
    }
    let (action, target_id) = match &rule.action {
        MailAction::Move(mailbox) => ("move", Some(number(mailbox)?)),
        MailAction::MarkRead => ("read", None),
        MailAction::Star => ("star", None),
    };
    let field = match rule.field.as_str() {
        "sender" => "from",
        "recipient" => "to",
        _ => "subject",
    };
    Ok(NewRule {
        field: field.to_owned(),
        contains: contains.to_owned(),
        action: action.to_owned(),
        target_id,
        is_enabled: rule.enabled,
    })
}

impl Capabilities {
    pub async fn mail_rules(&self, invocation: &Invocation) -> CapabilityResult<Vec<MailRule>> {
        let (user, mail) = self.owner(invocation).await?;
        let rules = mail.rules(user).await?;
        Ok(rules
            .into_iter()
            .map(|rule| MailRule {
                field: match rule.field.as_str() {
                    "from" => "sender",
                    "to" => "recipient",
                    _ => "subject",
                }
                .to_owned(),
                contains: rule.contains,
                action: match (rule.action.as_str(), rule.target_id) {
                    ("move", Some(target)) => MailAction::Move(target.to_string()),
                    ("read", _) => MailAction::MarkRead,
                    _ => MailAction::Star,
                },
                enabled: rule.is_enabled,
            })
            .collect())
    }

    pub async fn set_mail_rules(
        &self,
        invocation: &Invocation,
        rules: &[MailRule],
    ) -> CapabilityResult<()> {
        let (user, _) = self.owner(invocation).await?;
        if rules.len() > MAX_RULES {
            return Err(CapabilityError::Limit("at most 100 rules".into()));
        }
        let rules = rules
            .iter()
            .map(stored)
            .collect::<CapabilityResult<Vec<_>>>()?;
        let mut targets: Vec<i64> = rules.iter().filter_map(|rule| rule.target_id).collect();
        targets.sort_unstable();
        targets.dedup();
        let mut tx = self.db.begin().await?;
        let owned: i64 = sqlx::query_scalar(OWN_MAILBOXES)
            .bind(user)
            .bind(&targets)
            .fetch_one(&mut *tx)
            .await?;
        if usize::try_from(owned).ok() != Some(targets.len()) {
            return Err(CapabilityError::NotFound);
        }
        sqlx::query(CLEAR_RULES)
            .bind(user)
            .execute(&mut *tx)
            .await?;
        for (position, rule) in (0_i64..).zip(&rules) {
            sqlx::query(ADD_RULE)
                .bind(user)
                .bind(position)
                .bind(&rule.field)
                .bind(&rule.contains)
                .bind(&rule.action)
                .bind(rule.target_id)
                .bind(rule.is_enabled)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn mail_vacation(&self, invocation: &Invocation) -> CapabilityResult<MailVacation> {
        let (user, mail) = self.owner(invocation).await?;
        let found = mail.vacation(user).await?;
        Ok(MailVacation {
            enabled: found.is_enabled,
            subject: found.subject,
            text: found.body,
            start: found.starts_at,
            end: found.ends_at,
        })
    }

    pub async fn set_mail_vacation(
        &self,
        invocation: &Invocation,
        vacation: &MailVacation,
    ) -> CapabilityResult<()> {
        let (user, mail) = self.owner(invocation).await?;
        if vacation.subject.chars().count() > MAX_CONTAINS
            || vacation.text.chars().count() > MAX_VACATION
        {
            return Err(CapabilityError::Limit("the reply is too long".into()));
        }
        let stored = Vacation {
            is_enabled: vacation.enabled,
            subject: vacation.subject.clone(),
            body: vacation.text.clone(),
            starts_at: vacation.start,
            ends_at: vacation.end,
        };
        Ok(mail.set_vacation(user, &stored).await?)
    }

    pub async fn mail_signature(&self, invocation: &Invocation) -> CapabilityResult<String> {
        let (user, _) = self.owner(invocation).await?;
        let found: Option<String> = sqlx::query_scalar(SIGNATURE)
            .bind(user)
            .fetch_optional(&self.db)
            .await?;
        Ok(found.unwrap_or_default())
    }

    pub async fn set_mail_signature(
        &self,
        invocation: &Invocation,
        signature: &str,
    ) -> CapabilityResult<()> {
        let (user, _) = self.owner(invocation).await?;
        if signature.chars().count() > MAX_SIGNATURE {
            return Err(CapabilityError::Limit(
                "a signature has 4000 characters at most".into(),
            ));
        }
        sqlx::query(SET_SIGNATURE)
            .bind(user)
            .bind(signature)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
