use std::collections::{BTreeMap, BTreeSet};

use acloud_base::secret::unix_now;
use acloud_people::managers::{Ability, Reach};
use acloud_people::{Administrator, By};
use acloud_rights::Refusals;
use sqlx::PgConnection;

use super::DEFAULT_COMPONENT_SCOPE;
use super::error::ComponentError;
use super::generations::lock_scope;
use super::resolve::Graph;
use super::stopped::{Stopped, first_stopped};

const LOCK: &str = "SELECT scope FROM plugin_component_scopes WHERE scope = $1 FOR UPDATE";
const APPS: &str = "SELECT p.id, coalesce(p.manifest_json ->> 'name', p.id) AS name,
        m.manager_id, m.set_name, s.stopped_at, u.display_name AS stopped_by,
        s.what AS stopped_what, s.why AS stopped_why
    FROM plugins p LEFT JOIN plugin_management m ON m.plugin_id = p.id
    LEFT JOIN plugin_stops s ON s.plugin_id = p.id
    LEFT JOIN users u ON u.id = s.stopped_by
    WHERE p.id = ANY ($1)";
const SOURCES: &str = "SELECT r.id, r.name, m.manager_id, m.set_name, NULL::bigint AS stopped_at,
        NULL AS stopped_by, NULL AS stopped_what, NULL AS stopped_why
    FROM plugin_registries r LEFT JOIN plugin_source_management m ON m.source_id = r.id
    WHERE r.id = $1 OR lower(trim(r.public_key_ed25519)) IN
        ($2, (SELECT lower(trim(own.public_key_ed25519)) FROM plugin_registries own WHERE own.id = $1))";
const HOLD: &str = "INSERT INTO plugin_management (plugin_id, manager_id, set_name, since)
    VALUES ($1, $2, $3, $4) ON CONFLICT (plugin_id) DO NOTHING";
const ENDED: &str = "SELECT plugin_id, allowed_at IS NOT NULL FROM plugin_management_ended
    WHERE plugin_id = ANY ($1) AND manager_id = $2";
const BEGIN_AGAIN: &str =
    "DELETE FROM plugin_management_ended WHERE plugin_id = $1 AND manager_id = $2";
const HOLD_SOURCE: &str = "INSERT INTO plugin_source_management
    (source_id, manager_id, set_name, since) VALUES ($1, $2, $3, $4)
    ON CONFLICT (source_id) DO NOTHING";

#[derive(Clone, Debug, sqlx::FromRow)]
pub(super) struct Found {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) manager_id: Option<String>,
    pub(super) set_name: Option<String>,
    pub(super) stopped_at: Option<i64>,
    stopped_by: Option<String>,
    stopped_what: Option<String>,
    stopped_why: Option<String>,
}

impl Found {
    fn is_of(&self, reach: &Reach) -> bool {
        self.manager_id.as_ref() == Some(&reach.manager)
    }

    pub(super) fn managed(&self) -> ComponentError {
        ComponentError::Managed {
            name: self.name.clone(),
            manager: self.manager_id.clone().unwrap_or_default(),
        }
    }

    fn stopped(&self, at: i64) -> ComponentError {
        ComponentError::Stopped(Box::new(Stopped {
            name: self.name.clone(),
            what: self.stopped_what.clone().unwrap_or_default(),
            by: self.stopped_by.clone().unwrap_or_default(),
            why: self.stopped_why.clone().unwrap_or_default(),
            at,
        }))
    }
}

pub struct Entered<'a> {
    pub(super) by: Administrator<'a>,
    reach: Option<Reach>,
}

fn decide(found: Option<&Found>, reach: Option<&Reach>) -> Result<(), ComponentError> {
    match (found, reach) {
        (Some(found), Some(reach)) if found.is_of(reach) => {
            if found.set_name.as_ref() != Some(&reach.set) {
                return Err(ComponentError::InSet {
                    name: found.name.clone(),
                    set: found.set_name.clone().unwrap_or_default(),
                });
            }
            found.stopped_at.map_or(Ok(()), |at| Err(found.stopped(at)))
        }
        (Some(found), _) if found.manager_id.is_some() => Err(found.managed()),
        (Some(found), Some(_)) => Err(ComponentError::NotTaken {
            name: found.name.clone(),
        }),
        (Some(_) | None, None) | (None, Some(_)) => Ok(()),
    }
}

pub(super) async fn lock(c: &mut PgConnection) -> Result<(), ComponentError> {
    let locked = sqlx::query(LOCK)
        .bind(DEFAULT_COMPONENT_SCOPE)
        .fetch_optional(&mut *c)
        .await?;
    if locked.is_none() {
        lock_scope(c, DEFAULT_COMPONENT_SCOPE).await?;
    }
    Ok(())
}

pub(super) async fn found(
    c: &mut PgConnection,
    apps: &[&str],
) -> Result<BTreeMap<String, Found>, ComponentError> {
    let rows: Vec<Found> = sqlx::query_as(APPS).bind(apps).fetch_all(c).await?;
    Ok(rows.into_iter().map(|row| (row.id.clone(), row)).collect())
}

pub async fn enter<'a>(
    c: &mut PgConnection,
    app: &str,
    by: &'a By<'_>,
) -> Result<Entered<'a>, ComponentError> {
    let managing = by.managing(c, Ability::WriteApps).await?;
    lock(c).await?;
    let entered = Entered {
        by: managing.by,
        reach: managing.reach,
    };
    entered.require(c, [app]).await?;
    Ok(entered)
}

#[derive(Clone, Copy, Default)]
pub(super) struct Named<'a> {
    pub(super) source: &'a str,
    pub(super) key: &'a str,
}

impl<'a> Named<'a> {
    pub(super) const fn source_or_key(self) -> &'a str {
        if self.source.is_empty() {
            self.key
        } else {
            self.source
        }
    }
}

pub(super) async fn enter_source<'a>(
    c: &mut PgConnection,
    Named { source, key }: Named<'_>,
    by: &'a By<'_>,
) -> Result<Entered<'a>, ComponentError> {
    let managing = by.managing(c, Ability::WriteSources).await?;
    lock(c).await?;
    let rows: Vec<Found> = sqlx::query_as(SOURCES)
        .bind(source)
        .bind(key.trim().to_ascii_lowercase())
        .fetch_all(c)
        .await?;
    for row in &rows {
        decide(Some(row), managing.reach.as_ref())?;
    }
    Ok(Entered {
        by: managing.by,
        reach: managing.reach,
    })
}

pub(super) async fn look<'a>(
    c: &mut PgConnection,
    by: &'a By<'_>,
) -> Result<Entered<'a>, ComponentError> {
    let managing = by.managing(c, Ability::ReadApps).await?;
    Ok(Entered {
        by: managing.by,
        reach: managing.reach,
    })
}

pub(super) async fn read_source(c: &mut PgConnection, by: &By<'_>) -> acloud_base::Result<()> {
    by.managing(c, Ability::WriteSources).await?;
    Ok(())
}

pub async fn destroy<'a>(
    c: &mut PgConnection,
    app: &str,
    by: &'a By<'_>,
) -> Result<Entered<'a>, ComponentError> {
    by.administering(c).await?;
    enter(c, app, by).await
}

pub(super) async fn overrule<'a>(
    c: &mut PgConnection,
    by: &'a By<'_>,
) -> Result<Entered<'a>, ComponentError> {
    let by = by.administering(c).await?;
    lock(c).await?;
    Ok(Entered { by, reach: None })
}

pub(super) async fn enter_to_adopt<'a>(
    c: &mut PgConnection,
    ability: Ability,
    by: &'a By<'_>,
) -> Result<(Entered<'a>, Reach), ComponentError> {
    let managing = by.managing(c, ability).await?;
    lock(c).await?;
    let reach = managing.reach.ok_or(acloud_base::Error::Forbidden)?;
    let entered = Entered {
        by: managing.by,
        reach: Some(reach.clone()),
    };
    Ok((entered, reach))
}

pub(super) async fn enter_everything<'a>(
    c: &mut PgConnection,
    by: &'a By<'_>,
) -> Result<Entered<'a>, ComponentError> {
    let managing = by.managing(c, Ability::WriteApps).await?;
    lock(c).await?;
    Ok(Entered {
        by: managing.by,
        reach: managing.reach,
    })
}

impl<'a> Entered<'a> {
    pub const fn by(&self) -> Administrator<'a> {
        self.by
    }

    pub(super) const fn is_manager(&self) -> bool {
        self.reach.is_some()
    }

    pub(super) fn allows_new(&self) -> bool {
        let may = |reach: &Reach| reach.may(Ability::ApproveApps);
        self.reach.as_ref().is_none_or(may)
    }

    pub fn require_approval(&self, what: impl FnOnce() -> String) -> Result<(), ComponentError> {
        if self.allows_new() {
            return Ok(());
        }
        Err(ComponentError::NeedsApproval { what: what() })
    }

    pub(super) async fn require<'b>(
        &self,
        c: &mut PgConnection,
        apps: impl IntoIterator<Item = &'b str>,
    ) -> Result<(), ComponentError> {
        let apps: Vec<&str> = apps.into_iter().collect();
        let reach = self.reach.as_ref();
        if reach.is_some_and(|reach| apps.iter().any(|app| !reach.reaches(app))) {
            return Err(acloud_base::Error::Forbidden.into());
        }
        let found = found(c, &apps).await?;
        for app in &apps {
            decide(found.get(*app), reach)?;
        }
        let new: Vec<&str> = apps
            .into_iter()
            .filter(|app| !found.contains_key(*app))
            .collect();
        if reach.is_some()
            && let Some(stopped) = first_stopped(c, &new).await?
        {
            return Err(ComponentError::Stopped(Box::new(stopped)));
        }
        let ended = self.ended(c, &new).await?;
        match ended.into_iter().find(|(_, is_allowed)| !is_allowed) {
            Some((name, _)) => Err(ComponentError::NeedsAllowance { name }),
            None => Ok(()),
        }
    }

    async fn ended(
        &self,
        c: &mut PgConnection,
        apps: &[&str],
    ) -> Result<BTreeMap<String, bool>, ComponentError> {
        let Some(reach) = self.reach.as_ref().filter(|_| !apps.is_empty()) else {
            return Ok(BTreeMap::new());
        };
        let rows: Vec<(String, bool)> = sqlx::query_as(ENDED)
            .bind(apps)
            .bind(&reach.manager)
            .fetch_all(c)
            .await?;
        Ok(rows.into_iter().collect())
    }

    pub(super) async fn require_takeover(
        &self,
        c: &mut PgConnection,
        app: &Found,
    ) -> Result<(), ComponentError> {
        let name = app.name.clone();
        match self.ended(c, &[&app.id]).await?.get(&app.id) {
            Some(true) => Ok(()),
            Some(false) => Err(ComponentError::NeedsAllowance { name }),
            None => self.require_takeover_of(name),
        }
    }

    pub(super) fn require_takeover_of(&self, name: String) -> Result<(), ComponentError> {
        if self.reach.as_ref().is_some_and(Reach::takes_over) {
            return Ok(());
        }
        Err(ComponentError::NeedsTakeover { name })
    }

    pub(super) async fn hold(&self, c: &mut PgConnection, app: &str) -> Result<(), ComponentError> {
        self.held(c, HOLD, app).await?;
        if let Some(reach) = &self.reach {
            sqlx::query(BEGIN_AGAIN)
                .bind(app)
                .bind(&reach.manager)
                .execute(c)
                .await?;
        }
        Ok(())
    }

    pub(super) async fn hold_source(
        &self,
        c: &mut PgConnection,
        source: &str,
    ) -> Result<(), ComponentError> {
        self.held(c, HOLD_SOURCE, source).await
    }

    async fn held(
        &self,
        c: &mut PgConnection,
        statement: &'static str,
        id: &str,
    ) -> Result<(), ComponentError> {
        let Some(reach) = &self.reach else {
            return Ok(());
        };
        sqlx::query(statement)
            .bind(id)
            .bind(&reach.manager)
            .bind(&reach.set)
            .bind(unix_now())
            .execute(c)
            .await?;
        Ok(())
    }

    pub(super) async fn require_others_unchanged(
        &self,
        c: &mut PgConnection,
        before: Option<&Graph>,
        after: &Graph,
        refused: &Refusals,
    ) -> Result<(), ComponentError> {
        let before = before
            .map(|graph| wired(graph, refused))
            .unwrap_or_default();
        let after = wired(after, refused);
        let changed: BTreeSet<&str> = before
            .keys()
            .chain(after.keys())
            .filter(|app| before.get(*app) != after.get(*app))
            .copied()
            .collect();
        self.require(c, changed).await
    }
}

type Wired<'a> = (&'a str, BTreeSet<(&'a str, &'a str)>);

fn wired<'a>(graph: &'a Graph, refused: &Refusals) -> BTreeMap<&'a str, Wired<'a>> {
    graph
        .order
        .iter()
        .map(|member| {
            let used = graph
                .edges
                .iter()
                .filter(|edge| edge.consumer == member.plugin)
                .filter(|edge| !refused.connection(&edge.consumer, &edge.interface, &edge.provider))
                .map(|edge| (edge.interface.as_str(), edge.provider.as_str()));
            let wired = (member.digest.as_str(), used.collect());
            (member.plugin.as_str(), wired)
        })
        .collect()
}
