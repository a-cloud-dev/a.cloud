use std::time::Duration;

use acloud_core::profile::Day;
use acloud_runtime::{Authorizer, Caller, Digest, EntryRequest, PluginId, Val};
use futures_util::future::join_all;
use tokio_util::sync::CancellationToken;

use super::engine::Endpoint;
use super::failure::RuntimeFailure;
use super::flight::Flight;
use super::generations::Lease;

pub(super) const SHELL_INTERFACE: &str = "acloud:shell/contributions@1.0.0";
const AGENDA_FUNCTION: &str = "agenda";
const PATIENCE: Duration = Duration::from_secs(2);
const ENTRIES_PER_APP: u32 = 20;
const VALUE_BYTES: usize = 64 * 1024;
const MICROS: i64 = 1_000_000;

pub(crate) struct AgendaItem {
    pub(crate) plugin: String,
    pub(crate) title: String,
    pub(crate) detail: String,
    pub(crate) path: String,
    pub(crate) starts_at: Option<i64>,
}

fn text(fields: &[(String, Val)], name: &str) -> Option<String> {
    match fields.iter().find(|(key, _)| key == name)? {
        (_, Val::String(text)) => Some(text.clone()),
        _ => None,
    }
}

fn starts_at(fields: &[(String, Val)]) -> Option<Option<i64>> {
    match fields.iter().find(|(key, _)| key == "starts-at")? {
        (_, Val::Option(None)) => Some(None),
        (_, Val::Option(Some(at))) => match at.as_ref() {
            Val::S64(micros) => Some(Some(micros.div_euclid(MICROS))),
            _ => None,
        },
        _ => None,
    }
}

fn item(plugin: &str, value: &Val) -> Option<AgendaItem> {
    let Val::Record(fields) = value else {
        return None;
    };
    Some(AgendaItem {
        plugin: plugin.to_owned(),
        title: text(fields, "title")?,
        detail: text(fields, "detail")?,
        path: text(fields, "path")?,
        starts_at: starts_at(fields)?,
    })
}

fn items(plugin: &str, results: &[Val]) -> Result<Vec<AgendaItem>, String> {
    let malformed = || "the answer is malformed".to_owned();
    match results {
        [Val::Result(Ok(Some(found)))] => match found.as_ref() {
            Val::List(entries) => entries
                .iter()
                .take(ENTRIES_PER_APP as usize)
                .map(|entry| item(plugin, entry).ok_or_else(malformed))
                .collect(),
            _ => Err(malformed()),
        },
        [Val::Result(Err(Some(why)))] => match why.as_ref() {
            Val::String(why) => Err(why.clone()),
            _ => Err(malformed()),
        },
        _ => Err(malformed()),
    }
}

impl Flight {
    pub(crate) async fn agenda(
        &self,
        caller: &Caller,
        day: Day,
    ) -> Result<Vec<AgendaItem>, RuntimeFailure> {
        let lease = self.lease().await?;
        let serving = &lease.serving;
        let mut asked: Vec<&String> = serving
            .shell_plugins
            .intersection(&serving.page_plugins)
            .filter(|plugin| !serving.left_out.contains(*plugin))
            .collect();
        asked.sort();
        let answers = asked.into_iter().map(async |plugin| {
            if !self.may_enter(&lease, plugin, caller).await {
                return Vec::new();
            }
            self.agenda_of(&lease, plugin, caller, day)
                .await
                .unwrap_or_else(|reason| {
                    tracing::warn!(plugin, reason, "an app is left out of the day");
                    Vec::new()
                })
        });
        Ok(join_all(answers).await.into_iter().flatten().collect())
    }

    async fn may_enter(&self, lease: &Lease, plugin: &str, caller: &Caller) -> bool {
        let engine = self.engine();
        let (scope, number) = (caller.scope.as_str(), lease.serving.number);
        let live = &engine.cloud.plugins;
        let Ok(Some(digest)) = live.live_component_digest(scope, number, plugin).await else {
            return false;
        };
        let entry = EntryRequest {
            caller: caller.clone(),
            generation: lease.serving.id.clone(),
            plugin: PluginId::new(plugin),
            digest: Digest::new(digest),
            interface: SHELL_INTERFACE.to_owned(),
            function: AGENDA_FUNCTION.to_owned(),
        };
        engine.authority.authorize_entry(&entry).await.is_ok()
    }

    async fn agenda_of(
        &self,
        lease: &Lease,
        plugin: &str,
        caller: &Caller,
        day: Day,
    ) -> Result<Vec<AgendaItem>, String> {
        let endpoint = Endpoint {
            interface: SHELL_INTERFACE,
            function: AGENDA_FUNCTION,
            missing: "no day",
            exported: true,
            value_bytes: Some(VALUE_BYTES),
            timeout: PATIENCE,
        };
        let args = vec![
            Val::S64(day.start.saturating_mul(MICROS)),
            Val::S64(day.end.saturating_mul(MICROS)),
            Val::U32(ENTRIES_PER_APP),
        ];
        let reader = Caller {
            read_only: true,
            ..caller.clone()
        };
        let cancel = CancellationToken::new();
        let results = self
            .engine()
            .call(lease, plugin, endpoint, reader, (args, Vec::new()), cancel)
            .await
            .map_err(|failure| failure.to_string())?;
        items(plugin, &results)
    }
}
