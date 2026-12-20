use std::sync::Arc;

use figcraft_collab::Presence;
use figcraft_engine::{Session, collab::EngineRecompute};
use serde::Serialize;
use serde_json::{Value, json};

use super::{Design, MAX_COORD, MAX_NODES, Reply, node_id};
use crate::live_client::{LiveClient, LiveStatus};

#[derive(Default)]
pub(super) enum Live {
    #[default]
    Solo,
    Joining,
    Active(Box<LiveClient>),
    Fenced {
        status: Option<LiveStatus>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ResultMeta {
    #[serde(skip_serializing_if = "Option::is_none")]
    snapshot: Option<Value>,
    state: &'static str,
    pending: bool,
    read_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    seq: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notices: Vec<String>,
    peers: Vec<Value>,
}

pub(super) struct Wire {
    pub meta: Value,
    pub frames: Vec<Vec<u8>>,
}

impl Wire {
    pub fn plain(meta: Value) -> Self {
        Self {
            meta,
            frames: Vec::new(),
        }
    }
}

impl Live {
    pub fn solo(&self) -> bool {
        matches!(self, Self::Solo)
    }

    pub fn enter(&mut self, design: &Design) -> Reply<Vec<u8>> {
        if !self.solo() {
            return Err(
                "The live session has already been opened. Start a fresh worker to rejoin.".into(),
            );
        }
        if design.source_format != "figcraft" {
            return Err("Figma originals cannot join a live Design session.".into());
        }
        if design.session.ds().map_err(|e| e.to_string())?.is_dirty() {
            return Err("Save the local changes before joining live Design.".into());
        }
        let hello = LiveClient::hello().map_err(|e| e.to_string())?;
        *self = Self::Joining;
        Ok(hello)
    }

    pub fn note(
        &self,
        snapshot: Option<Value>,
        frames: Vec<Vec<u8>>,
        notices: Vec<String>,
    ) -> Wire {
        let (state, status) = match self {
            Self::Solo => ("solo", None),
            Self::Joining => ("joining", None),
            Self::Active(client) => ("live", Some(client.status())),
            Self::Fenced { status } => ("fenced", *status),
        };
        let peers = match self {
            Self::Active(client) => client
                .peers()
                .take(128)
                .map(|p| {
                    let presence = client.peer_presence(p.client_id);
                    let cursor = presence.and_then(|sample| sample.cursor).map(|(page, x, y)| {
                        json!({"pageId": page.to_string(), "x": x, "y": y})
                    });
                    let selection: Vec<_> = presence.and_then(|sample| sample.selection.as_ref())
                        .into_iter().flatten().take(32).map(ToString::to_string).collect();
                    json!({"id": p.client_id, "name": p.name, "color": p.color, "cursor": cursor, "selection": selection})
                })
                .collect(),
            _ => Vec::new(),
        };
        let meta = ResultMeta {
            snapshot,
            state,
            pending: status.is_some_and(|s| s.pending != 0),
            read_only: !self.solo() && (state != "live" || status.is_none_or(|s| s.read_only)),
            seq: status.map(|s| s.seq.to_string()),
            notices: notices
                .into_iter()
                .take(32)
                .map(|s| s.chars().take(300).collect())
                .collect(),
            peers,
        };
        Wire {
            meta: json!(meta),
            frames,
        }
    }

    pub fn fence(&mut self, notice: Option<&str>) -> Wire {
        let status = match self {
            Self::Active(client) => {
                let status = client.status();
                client.fence();
                Some(status)
            }
            Self::Fenced { status } => *status,
            _ => None,
        };
        *self = Self::Fenced { status };
        self.note(
            None,
            Vec::new(),
            notice.map(str::to_owned).into_iter().collect(),
        )
    }

    pub fn snapshot(&self, mut snapshot: Value) -> Value {
        if !self.solo() {
            snapshot["canUndo"] = json!(false);
            snapshot["canRedo"] = json!(false);
        }
        snapshot
    }

    pub fn receive(&mut self, design: &mut Design, bytes: &[u8]) -> Reply<Wire> {
        match self {
            Self::Solo => Err("Design is not joining a live session.".into()),
            Self::Fenced { .. } => {
                Err("This live session is fenced; reopen the file to rejoin.".into())
            }
            Self::Joining => {
                let client = match LiveClient::welcome(bytes) {
                    Ok(client) if client.document().node_count() <= MAX_NODES => client,
                    _ => return Ok(self.fence(Some("Live Design did not receive a supported document. Reopen the file to retry."))),
                };
                design.session = Session::with_document(client.document().clone());
                design.issues.clear();
                *self = Self::Active(Box::new(client));
                let snap = self.snapshot(design.snapshot()?);
                Ok(self.note(Some(snap), Vec::new(), Vec::new()))
            }
            Self::Active(client) => {
                let update = match client.apply(bytes, &EngineRecompute) {
                    Ok(update) => update,
                    Err(_) => {
                        return Ok(self.fence(Some(
                            "The Design session was interrupted. Reopen the file to retry.",
                        )));
                    }
                };
                if client.document().node_count() > MAX_NODES {
                    return Ok(self.fence(Some(
                        "The shared Design document exceeded the editor's layer limit.",
                    )));
                }
                let snap = if update.refresh_document {
                    let uid = design.session.ds().map_err(|e| e.to_string())?.uid;
                    design
                        .session
                        .apply_remote(uid, Arc::new(client.document().clone()));
                    Some(self.snapshot(design.snapshot()?))
                } else {
                    None
                };
                Ok(self.note(snap, update.outgoing, update.notices))
            }
        }
    }

    pub fn command(&mut self, design: &mut Design, op: &str, args: Value) -> Reply<Wire> {
        if self.solo() || matches!(op, "snapshot" | "page.select") {
            return Ok(Wire::plain(self.snapshot(design.command(op, args)?)));
        }
        if !matches!(op, "rectangle.create" | "rectangle.update" | "layer.update") {
            return Err("Only layer editing is available in a live session. Local undo and redo are disabled.".into());
        }
        let Self::Active(client) = self else {
            return Err("The Design session is not ready for edits.".into());
        };
        let status = client.status();
        if status.read_only {
            return Err("This live Design session is read-only.".into());
        }
        if status.pending != 0 {
            return Err("Wait for the collaboration server to confirm the previous edit.".into());
        }
        let ds = design.session.ds().map_err(|e| e.to_string())?;
        let (uid, previous) = (ds.uid, Arc::clone(&ds.doc));
        let snapshot = design.command(op, args)?;
        let submitted = client.submit(design.session.doc().map_err(|e| e.to_string())?);
        match submitted {
            Ok(frame) => {
                // Use the reconciled client view after the edit, including namespaced IDs.
                design
                    .session
                    .apply_remote(uid, Arc::new(client.document().clone()));
                let created = snapshot.get("createdId").cloned();
                let mut snap = self.snapshot(design.snapshot()?);
                if let Some(id) = created {
                    snap["createdId"] = id;
                }
                Ok(self.note(Some(snap), frame.into_iter().collect(), Vec::new()))
            }
            Err(_) => {
                design.session.apply_remote(uid, previous);
                let mut fenced = self.fence(Some(
                    "The last edit could not be sent. Reopen the file before editing again.",
                ));
                fenced.meta["snapshot"] = self.snapshot(design.snapshot()?);
                Ok(fenced)
            }
        }
    }

    pub fn copy_allowed(&self) -> bool {
        matches!(self, Self::Active(_) | Self::Fenced { status: Some(_) })
    }

    pub fn presence(&self, design: &Design, args: Value) -> Reply<Wire> {
        let Self::Active(client) = self else {
            return Err("Design is not in a live session.".into());
        };
        let page = design.session.page().map_err(|e| e.to_string())?;
        let cursor = match (args["x"].as_f64(), args["y"].as_f64()) {
            (Some(x), Some(y))
                if x.is_finite()
                    && y.is_finite()
                    && x.abs() <= MAX_COORD
                    && y.abs() <= MAX_COORD =>
            {
                Some((page, x, y))
            }
            (None, None) => None,
            _ => return Err("The collaboration pointer has invalid coordinates.".into()),
        };
        let doc = design.session.doc().map_err(|e| e.to_string())?;
        let selection = args["selection"].as_array().and_then(|items| {
            (items.len() <= 32).then(|| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().and_then(|id| node_id(id).ok()))
                    .filter(|id| doc.page_of(*id) == Some(page))
                    .collect()
            })
        });
        let bytes = client
            .presence(Presence {
                cursor,
                selection,
                ..Presence::default()
            })
            .map_err(|e| e.to_string())?;
        Ok(self.note(None, vec![bytes], Vec::new()))
    }
}
