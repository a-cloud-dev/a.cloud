use std::collections::{BTreeMap, BTreeSet};

use acloud_base::Result;
use acloud_base::audit::append;
use acloud_base::notices::{Notice, leave};
use acloud_base::secret::unix_now;
use acloud_people::Administrator;
use sqlx::PgConnection;

mod listed;

pub use listed::answer_author;
pub(super) use listed::take_over;

use super::artifacts::ComponentStaging;
use super::error::ComponentError;
use super::installed::shown_name_in;
use super::withdrawals::administrators;

const SHOWN_OF_A_KEY: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyChange {
    pub app: String,
    pub from: String,
    pub to: String,
    pub is_signed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Author {
    pub key: String,
    pub changes: Vec<KeyChange>,
}

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct AuthorQuestion {
    pub plugin_id: String,
    pub registry: String,
    pub from_key: String,
    pub to_key: String,
    pub is_installed: bool,
    pub is_declined: bool,
    name: String,
}

#[derive(Clone, Copy, Debug)]
pub struct AuthorAnswer<'a> {
    pub app: &'a str,
    pub key: &'a str,
    pub accepts: bool,
}

#[derive(Default)]
struct Keys {
    current: Option<String>,
    known: BTreeSet<String>,
}

fn followed<'a>(
    app: &str,
    (current, known): (&'a str, &'a BTreeSet<String>),
    changes: &'a [KeyChange],
) -> Vec<&'a str> {
    let mut seen: BTreeSet<&str> = known.iter().map(String::as_str).collect();
    seen.insert(current);
    let mut at = current;
    let mut path = Vec::new();
    loop {
        let next: BTreeSet<&str> = changes
            .iter()
            .filter(|one| one.is_signed && one.app == app && one.from == at)
            .map(|one| one.to.as_str())
            .filter(|to| !seen.contains(to))
            .collect();
        let mut next = next.into_iter();
        let (Some(only), None) = (next.next(), next.next()) else {
            return path;
        };
        seen.insert(only);
        path.push(only);
        at = only;
    }
}

impl Keys {
    async fn load(c: &mut PgConnection, app: &str) -> Result<Self> {
        let rows: Vec<(String, bool)> = sqlx::query_as(
            "SELECT author_key, left_at IS NULL FROM plugin_author_keys WHERE plugin_id = $1",
        )
        .bind(app)
        .fetch_all(c)
        .await?;
        let current = rows.iter().find(|(_, is_current)| *is_current);
        Ok(Self {
            current: current.map(|(key, _)| key.clone()),
            known: rows.into_iter().map(|(key, _)| key).collect(),
        })
    }

    fn admits<'a>(&'a self, app: &str, author: Option<&'a Author>) -> Option<Vec<&'a str>> {
        let Some(current) = self.current.as_deref() else {
            let Some(author) = author else {
                return Some(Vec::new());
            };
            let key = author.key.as_str();
            let mut path = followed(app, (key, &self.known), &author.changes);
            path.insert(0, key);
            return Some(path);
        };
        let author = author?;
        let path = followed(app, (current, &self.known), &author.changes);
        (*path.last().unwrap_or(&current) == author.key).then_some(path)
    }
}

const fn refused(plugin: String, was_removed: bool) -> ComponentError {
    if was_removed {
        ComponentError::LeftByOtherAuthor { plugin }
    } else {
        ComponentError::OtherAuthor { plugin }
    }
}

pub(super) async fn claim_author(
    c: &mut PgConnection,
    staging: &ComponentStaging<'_>,
    was_removed: bool,
    by: Administrator<'_>,
) -> std::result::Result<(), ComponentError> {
    let app = staging.artifact.plugin_id;
    let keys = Keys::load(c, app).await?;
    let Some(path) = keys.admits(app, staging.author) else {
        return Err(refused(app.to_owned(), was_removed));
    };
    if path.is_empty() {
        return Ok(());
    }
    move_along(c, app, &path).await?;
    let action = if keys.current.is_none() {
        "admin.app.author"
    } else {
        "admin.app.author_change"
    };
    let name = shown_name_in(staging.manifest, "en").unwrap_or(app);
    record(c, (action, app, name), keys.current.as_deref(), &path, by).await?;
    if keys.current.is_some() {
        tell(c, (app, name), None).await?;
    }
    Ok(())
}

async fn tell(c: &mut PgConnection, (app, name): (&str, &str), asks: Option<&str>) -> Result<()> {
    let mut details = BTreeMap::from([("name".to_owned(), name.to_owned())]);
    let (kind, title) = match asks {
        Some(registry) => {
            details.insert("registry".to_owned(), registry.to_owned());
            let title = format!("{registry} names a new author for {name}");
            ("author_question", title)
        }
        None => (
            "author_changed",
            format!("The author of {name} uses a new key"),
        ),
    };
    let notice = Notice {
        app: "store",
        kind,
        title: &title,
        details,
        href: Some(&format!("/admin/apps/{app}")),
    };
    let people = administrators(c).await?;
    leave(c, &people, &notice).await
}

async fn move_along(c: &mut PgConnection, app: &str, path: &[&str]) -> Result<()> {
    for key in path {
        sqlx::query(
            "UPDATE plugin_author_keys SET left_at = $2 WHERE plugin_id = $1 AND left_at IS NULL",
        )
        .bind(app)
        .bind(unix_now())
        .execute(&mut *c)
        .await?;
        sqlx::query(
            "INSERT INTO plugin_author_keys (plugin_id, author_key, since) VALUES ($1, $2, $3)",
        )
        .bind(app)
        .bind(key)
        .bind(unix_now())
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

async fn record(
    c: &mut PgConnection,
    (action, app, name): (&str, &str, &str),
    from: Option<&str>,
    path: &[&str],
    by: Administrator<'_>,
) -> std::result::Result<(), ComponentError> {
    let shown = |key: &&str| key.chars().take(SHOWN_OF_A_KEY).collect::<String>();
    let mut details = BTreeMap::new();
    if let Some(from) = &from {
        details.insert("from".to_owned(), shown(from));
    }
    let steps: Vec<String> = path.iter().map(shown).collect();
    details.insert("to".to_owned(), steps.join(", "));
    let event = by.event(action).about("app", app, name).with(details);
    Ok(append(c, &[event]).await?)
}

pub async fn question(c: &mut PgConnection, app: &str) -> Result<Option<AuthorQuestion>> {
    Ok(
        sqlx::query_as("SELECT * FROM plugin_author_questions WHERE plugin_id = $1")
            .bind(app)
            .fetch_optional(c)
            .await?,
    )
}

pub async fn current_authors(c: &mut PgConnection) -> Result<BTreeMap<String, String>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT plugin_id, author_key FROM plugin_author_keys WHERE left_at IS NULL",
    )
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{KeyChange, followed};

    fn signed(from: &str, to: &str) -> KeyChange {
        KeyChange {
            app: "tides".to_owned(),
            from: from.to_owned(),
            to: to.to_owned(),
            is_signed: true,
        }
    }

    fn after(current: &str, known: &[&str], changes: &[KeyChange]) -> String {
        let known: BTreeSet<String> = known.iter().map(|&key| key.to_owned()).collect();
        followed("tides", (current, &known), changes).join(" ")
    }

    #[test]
    fn several_changes_in_a_row_are_followed_from_wherever_a_server_stands() {
        let listed = [signed("b", "c"), signed("a", "b"), signed("c", "d")];
        assert_eq!(after("a", &["a"], &listed), "b c d");
        assert_eq!(after("c", &["c"], &listed), "d");
        assert_eq!(after("d", &["a", "b", "c", "d"], &listed), "");
        assert_eq!(after("z", &["z"], &listed), "");
    }

    #[test]
    fn no_change_leads_back_to_a_key_the_app_had() {
        let listed = [signed("a", "b"), signed("b", "a")];
        assert_eq!(after("a", &["a"], &listed), "b");
        assert_eq!(after("b", &["a", "b"], &listed), "");
    }

    #[test]
    fn two_changes_of_the_same_key_lead_nowhere() {
        let listed = [signed("a", "b"), signed("a", "c")];
        assert_eq!(after("a", &["a"], &listed), "");
        assert_eq!(after("a", &["a", "c"], &listed), "b");
    }

    #[test]
    fn only_signed_changes_of_the_app_itself_count() {
        let replaced = KeyChange {
            is_signed: false,
            ..signed("a", "b")
        };
        let other = KeyChange {
            app: "harbour".to_owned(),
            ..signed("a", "b")
        };
        assert_eq!(after("a", &["a"], &[replaced, other]), "");
    }
}
