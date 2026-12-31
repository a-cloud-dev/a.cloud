use std::collections::BTreeMap;

use acloud_base::notices::{Notice, notify};
use acloud_base::{Result, Tx};
use acloud_people::By;
use serde_json::Value;
use sqlx::PgConnection;

use super::door::read_source;
use super::error::ComponentError;
use super::model::PluginRegistry;
use super::withdrawals::administrators;

const LEEWAY_SECONDS: i64 = 86_400;
const SILENCE_SECONDS: i64 = 7 * 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IndexFault {
    #[error("this list of apps is older than the one already read")]
    Older,
    #[error("this list of apps is dated in the future")]
    Future,
    #[error("this list of apps has no date, the one already read had one")]
    Undated,
}

impl IndexFault {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Older => "registry_index_older",
            Self::Future => "registry_index_future",
            Self::Undated => "registry_index_undated",
        }
    }
}

pub(super) fn judge(
    made_at: Option<i64>,
    accepted: Option<i64>,
    now: i64,
) -> std::result::Result<(), IndexFault> {
    let made_at = made_at.filter(|made_at| *made_at >= 0);
    let latest = now.saturating_add(LEEWAY_SECONDS);
    let accepted = accepted.filter(|accepted| *accepted <= latest);
    match (made_at, accepted) {
        (Some(made_at), _) if made_at > latest => Err(IndexFault::Future),
        (Some(made_at), Some(accepted)) if made_at < accepted => Err(IndexFault::Older),
        (None, Some(_)) => Err(IndexFault::Undated),
        _ => Ok(()),
    }
}

pub async fn refuse_outdated(
    c: &mut PgConnection,
    source: &str,
    made_at: Option<i64>,
) -> std::result::Result<(), ComponentError> {
    let (now, accepted): (i64, Option<i64>) = sqlx::query_as(
        "SELECT extract(epoch FROM now())::bigint,
             (SELECT index_made_at FROM plugin_registries WHERE id = $1)",
    )
    .bind(source)
    .fetch_one(c)
    .await?;
    Ok(judge(made_at, accepted, now)?)
}

pub async fn accepted(c: &mut PgConnection) -> Result<Value> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id,
             'public_key_ed25519', public_key_ed25519, 'index_made_at', index_made_at)), '[]')
         FROM plugin_registries WHERE index_made_at IS NOT NULL",
    )
    .fetch_one(c)
    .await?)
}

pub async fn tell_silence(tx: &mut Tx, source: &PluginRegistry, by: &By<'_>) -> Result<()> {
    let c = tx.conn().await?;
    read_source(c, by).await?;
    let silent: Option<String> = sqlx::query_scalar(
        "UPDATE plugin_registries SET silence_told_at = extract(epoch FROM now())::bigint
         WHERE id = $1 AND url = $2 AND silence_told_at IS NULL
           AND synced_at <= extract(epoch FROM now())::bigint - $3
         RETURNING name",
    )
    .bind(&source.id)
    .bind(&source.url)
    .bind(SILENCE_SECONDS)
    .fetch_optional(&mut *c)
    .await?;
    let Some(name) = silent else {
        return Ok(());
    };
    let people = administrators(c).await?;
    let title = format!("{name} could not be read for 7 days");
    let notice = Notice {
        app: "store",
        kind: "registry_silent",
        title: &title,
        details: BTreeMap::from([("name".to_owned(), name.clone())]),
        href: Some("/admin/store?tab=registries"),
    };
    notify(tx, &people, &notice).await
}

#[cfg(test)]
mod tests {
    use super::{IndexFault, LEEWAY_SECONDS, judge};

    const NOW: i64 = 1_800_000_000;
    const IN_2099: i64 = 4_070_908_800;

    #[test]
    fn an_older_list_and_one_that_lost_its_date_are_refused() {
        for (made_at, accepted, expected) in [
            (None, None, Ok(())),
            (Some(NOW), None, Ok(())),
            (Some(NOW), Some(NOW - 1), Ok(())),
            (Some(NOW), Some(NOW), Ok(())),
            (Some(NOW - 1), Some(NOW), Err(IndexFault::Older)),
            (None, Some(NOW), Err(IndexFault::Undated)),
            (Some(-1), Some(NOW), Err(IndexFault::Undated)),
        ] {
            assert_eq!(judge(made_at, accepted, NOW), expected, "{made_at:?}");
        }
    }

    #[test]
    fn a_date_in_the_future_is_refused_and_blocks_nothing() {
        let latest = NOW + LEEWAY_SECONDS;
        assert_eq!(judge(Some(latest), None, NOW), Ok(()));
        assert_eq!(judge(Some(latest + 1), None, NOW), Err(IndexFault::Future));
        assert_eq!(judge(Some(NOW), Some(IN_2099), NOW), Ok(()));
        assert_eq!(
            judge(Some(IN_2099), Some(IN_2099), NOW),
            Err(IndexFault::Future)
        );
    }
}
