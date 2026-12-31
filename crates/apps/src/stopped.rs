use sqlx::PgConnection;

pub const WHOLE_APP: &str = "app";
const STOPPED: &str = "SELECT s.plugin_id AS name, s.what,
        coalesce(u.display_name, '') AS by, s.why, s.stopped_at AS at
    FROM plugin_stops s LEFT JOIN users u ON u.id = s.stopped_by
    WHERE s.plugin_id = ANY ($1) ORDER BY s.plugin_id LIMIT 1";

const LEFT_BEHIND: &str = "SELECT s.plugin_id AS app, coalesce(o.name, s.plugin_id) AS name,
        s.what, coalesce(u.display_name, '') AS by, s.why, s.stopped_at AS at
    FROM plugin_stops s LEFT JOIN users u ON u.id = s.stopped_by
    LEFT JOIN plugin_data_owners o ON o.plugin_id = s.plugin_id
    WHERE NOT EXISTS (SELECT 1 FROM plugins p WHERE p.id = s.plugin_id)
    ORDER BY s.stopped_at DESC, s.plugin_id";

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct LeftBehind {
    pub app: String,
    #[sqlx(flatten)]
    pub stop: Stopped,
}

pub async fn stops_left_behind(c: &mut PgConnection) -> acloud_base::Result<Vec<LeftBehind>> {
    Ok(sqlx::query_as(LEFT_BEHIND).fetch_all(c).await?)
}

pub async fn stop_of(c: &mut PgConnection, app: &str) -> acloud_base::Result<Option<Stopped>> {
    first_stopped(c, &[app]).await
}

pub(super) async fn first_stopped(
    c: &mut PgConnection,
    apps: &[&str],
) -> acloud_base::Result<Option<Stopped>> {
    Ok(sqlx::query_as(STOPPED).bind(apps).fetch_optional(c).await?)
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Stopped {
    pub name: String,
    pub what: String,
    pub by: String,
    pub why: String,
    pub at: i64,
}

impl std::fmt::Display for Stopped {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let day = jiff::Timestamp::from_second(self.at)
            .map(|moment| moment.strftime("%-d %B %Y").to_string())
            .unwrap_or_default();
        let Self {
            name,
            what,
            by,
            why,
            ..
        } = self;
        let by = if by.is_empty() {
            "an administrator"
        } else {
            by
        };
        if what == WHOLE_APP {
            write!(formatter, "{name} was switched off")?;
        } else {
            write!(formatter, "{name} lost the permission {what}, taken away")?;
        }
        write!(
            formatter,
            " by {by} on {day}: '{why}'. An administrator must hand it back on its page first."
        )
    }
}
