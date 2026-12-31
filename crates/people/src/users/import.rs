use std::collections::HashSet;

use acloud_base::passwords::minimum_length;

use super::{NewUser, Users, csv, validate_username};
use crate::By;
use crate::position::{PositionChange, is_too_long};
use acloud_base::secret::random_token;
use acloud_base::{Error, Result};

pub const MAX_ROWS: usize = 1000;
const GENERATED_PASSWORD_LENGTH: usize = 20;
const BYTES_PER_GB: i64 = 1_000_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub field: &'static str,
    pub code: &'static str,
    pub detail: String,
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub line: usize,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub password: Option<String>,
    pub groups: Vec<String>,
    pub quota_bytes: Option<i64>,
    pub title: String,
    pub department: String,
    pub problems: Vec<Problem>,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub row: Row,
    pub created: bool,
    pub generated_password: Option<String>,
}

impl Outcome {
    fn refuse(&mut self, code: &'static str) {
        let username = self.row.username.clone();
        self.row.problems.push(problem("username", code, username));
    }
}

fn problem(field: &'static str, code: &'static str, detail: impl Into<String>) -> Problem {
    Problem {
        field,
        code,
        detail: detail.into(),
    }
}

fn column(header: &[String], names: &[&str]) -> Option<usize> {
    header.iter().position(|cell| {
        let cell = cell.trim().to_lowercase().replace(['_', ' '], "");
        names.contains(&cell.as_str())
    })
}

pub fn parse(text: &str) -> Result<Vec<Row>> {
    let records = csv::records(text);
    let Some((header, body)) = records.split_first() else {
        return Err(Error::invalid("csv", "the file is empty"));
    };
    let Some(username) = column(header, &["username", "user", "login"]) else {
        return Err(Error::invalid(
            "csv",
            "the first line needs a username column",
        ));
    };
    if body.len() > MAX_ROWS {
        return Err(Error::invalid("csv", "at most 1000 people per import"));
    }
    let name = column(header, &["displayname", "name", "fullname"]);
    let email = column(header, &["email", "mail"]);
    let title = column(header, &["title", "jobtitle"]);
    let department = column(header, &["department"]);
    let password = column(header, &["password"]);
    let groups = column(header, &["groups", "group"]);
    let quota = column(header, &["quotagb", "quota"]);
    let cell = |row: &[String], index: Option<usize>| {
        index
            .and_then(|i| row.get(i))
            .map(|value| value.trim().to_owned())
            .unwrap_or_default()
    };
    Ok(body
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let mut parsed = Row {
                line: index + 2,
                username: cell(row, Some(username)),
                display_name: cell(row, name),
                email: Some(cell(row, email)).filter(|value| !value.is_empty()),
                title: cell(row, title),
                department: cell(row, department),
                password: Some(cell(row, password)).filter(|value| !value.is_empty()),
                groups: cell(row, groups)
                    .split(['|', ';'])
                    .map(|group| group.trim().to_owned())
                    .filter(|group| !group.is_empty())
                    .collect(),
                ..Row::default()
            };
            let quota_text = cell(row, quota);
            if !quota_text.is_empty() {
                match gigabytes(&quota_text) {
                    Some(bytes) => parsed.quota_bytes = Some(bytes),
                    None => parsed
                        .problems
                        .push(problem("quota", "invalid_quota", quota_text)),
                }
            }
            parsed
        })
        .collect())
}

fn gigabytes(text: &str) -> Option<i64> {
    let text = text.replace(',', ".");
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    if fraction.len() > 3
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let scale = 10_i64.pow(u32::try_from(fraction.len()).ok()?);
    let part: i64 = if fraction.is_empty() {
        0
    } else {
        fraction.parse().ok()?
    };
    whole
        .checked_mul(BYTES_PER_GB)?
        .checked_add(part * (BYTES_PER_GB / scale))
        .filter(|bytes| *bytes > 0)
}

fn group_ids(known: &[(String, i64)], names: &[String]) -> Vec<i64> {
    names
        .iter()
        .filter_map(|group| known.iter().find(|(name, _)| *name == group.to_lowercase()))
        .map(|(_, id)| *id)
        .collect()
}

fn is_email(value: &str) -> bool {
    value.len() <= 254
        && value.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && domain.contains('.') && !value.contains(' ')
        })
}

impl Users {
    async fn check(&self, rows: &mut [Row]) -> Result<Vec<(String, i64)>> {
        let known: Vec<(String, i64)> = sqlx::query_as("SELECT lower(name), id FROM groups")
            .fetch_all(&self.db)
            .await?;
        let taken: HashSet<String> = sqlx::query_scalar::<_, String>(
            "SELECT lower(username) FROM users UNION SELECT lower(email) FROM users WHERE email_confirmed",
        )
        .fetch_all(&self.db)
        .await?
        .into_iter()
        .collect();
        let minimum = minimum_length(&mut *self.db.acquire().await?).await?;
        let mut seen = HashSet::new();
        for row in rows.iter_mut() {
            if validate_username(&row.username).is_err() {
                row.problems.push(problem(
                    "username",
                    "invalid_username",
                    row.username.clone(),
                ));
            } else if taken.contains(&row.username.to_lowercase()) {
                row.problems
                    .push(problem("username", "exists", row.username.clone()));
            } else if !seen.insert(row.username.to_lowercase()) {
                row.problems
                    .push(problem("username", "duplicate", row.username.clone()));
            }
            if row.email.as_deref().is_some_and(|email| !is_email(email)) {
                row.problems.push(problem(
                    "email",
                    "invalid_email",
                    row.email.clone().unwrap_or_default(),
                ));
            }
            if row
                .password
                .as_deref()
                .is_some_and(|p| p.chars().count() < minimum || p.len() > 72)
            {
                row.problems
                    .push(problem("password", "invalid_password", String::new()));
            }
            for (field, text) in [("title", &row.title), ("department", &row.department)] {
                if is_too_long(text) {
                    row.problems.push(problem(field, "too_long", text.clone()));
                }
            }
            for group in &row.groups {
                if !known.iter().any(|(name, _)| *name == group.to_lowercase()) {
                    row.problems
                        .push(problem("groups", "unknown_group", group.clone()));
                }
            }
        }
        Ok(known)
    }

    pub async fn import(
        &self,
        by: &By<'_>,
        mut rows: Vec<Row>,
        dry_run: bool,
        all_or_nothing: bool,
    ) -> Result<Vec<Outcome>> {
        let known = self.check(&mut rows).await?;
        let blocked = all_or_nothing && rows.iter().any(|row| !row.problems.is_empty());
        let mut outcomes: Vec<Outcome> = Vec::with_capacity(rows.len());
        let mut has_failed = false;
        for row in rows {
            let mut outcome = Outcome {
                row,
                created: false,
                generated_password: None,
            };
            if dry_run || blocked || !outcome.row.problems.is_empty() {
                outcomes.push(outcome);
                continue;
            }
            if has_failed {
                outcome.refuse("not_tried");
            } else if let Err(error) = self.create_row(by, &known, &mut outcome).await {
                if outcomes.iter().all(|earlier| !earlier.created) {
                    return Err(error);
                }
                tracing::error!(%error, line = outcome.row.line, "an import of people broke off");
                outcome.refuse("failed");
                has_failed = true;
            }
            outcomes.push(outcome);
        }
        Ok(outcomes)
    }

    async fn create_row(
        &self,
        by: &By<'_>,
        known: &[(String, i64)],
        outcome: &mut Outcome,
    ) -> Result<()> {
        let row = &outcome.row;
        let password = row
            .password
            .clone()
            .unwrap_or_else(|| random_token(GENERATED_PASSWORD_LENGTH));
        let new = NewUser {
            username: row.username.clone(),
            display_name: row.display_name.clone(),
            email: row.email.clone(),
            password: password.clone(),
            is_admin: false,
            quota_bytes: row.quota_bytes,
        };
        let ids = group_ids(known, &row.groups);
        let position = PositionChange {
            title: Some(row.title.clone()),
            department: Some(row.department.clone()),
        };
        match self.create_in_groups(by, new, &position, &ids).await {
            Ok(_) => {
                outcome.created = true;
                outcome.generated_password = row.password.is_none().then_some(password);
            }
            Err(Error::Invalid { field, reason }) => outcome
                .row
                .problems
                .push(problem(field, "rejected", reason)),
            Err(error) if error.is_unique_violation() => outcome.refuse("exists"),
            Err(error) => return Err(error),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::gigabytes;

    #[test]
    fn storage_limits_accept_dots_commas_and_refuse_the_rest() {
        assert_eq!(gigabytes("2"), Some(2_000_000_000));
        assert_eq!(gigabytes("1.5"), Some(1_500_000_000));
        assert_eq!(gigabytes("0,25"), Some(250_000_000));
        assert_eq!(gigabytes(".5"), Some(500_000_000));
        assert_eq!(gigabytes("1.2345"), None);
        assert_eq!(gigabytes("-1"), None);
        assert_eq!(gigabytes("0"), None);
        assert_eq!(gigabytes("0,000"), None);
        assert_eq!(gigabytes("x"), None);
    }
}
