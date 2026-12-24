use std::collections::HashMap;

use serde::Serialize;

use super::fuse::Fused;
use super::{Kind, Search};
use crate::Result;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Target {
    None,
    File {
        parent: Option<i64>,
        folder: bool,
    },
    Chat {
        room: String,
        room_name: Option<String>,
    },
}

fn ids_of(verified: &[Fused], kind: Kind) -> Vec<i64> {
    verified
        .iter()
        .filter(|f| f.kind == kind.code())
        .map(|f| f.ref_id)
        .collect()
}

impl Search {
    pub(super) async fn targets(&self, verified: &[Fused]) -> Result<HashMap<(i16, i64), Target>> {
        let file_ids = ids_of(verified, Kind::File);
        let chat_ids = ids_of(verified, Kind::Chat);
        let (files, chat) =
            tokio::try_join!(self.file_targets(&file_ids), self.chat_targets(&chat_ids),)?;
        let mut found = HashMap::with_capacity(files.len() + chat.len());
        found.extend(files);
        found.extend(chat);
        Ok(found)
    }

    async fn file_targets(&self, ids: &[i64]) -> Result<Vec<((i16, i64), Target)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows: Vec<(i64, Option<i64>, bool)> =
            sqlx::query_as("SELECT id, parent_id, is_dir FROM nodes WHERE id = ANY($1)")
                .bind(ids)
                .fetch_all(&self.db)
                .await?;
        Ok(rows
            .into_iter()
            .map(|(id, parent, folder)| ((Kind::File.code(), id), Target::File { parent, folder }))
            .collect())
    }

    async fn chat_targets(&self, ids: &[i64]) -> Result<Vec<((i16, i64), Target)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows: Vec<(i64, String, Option<String>)> = sqlx::query_as(
            "SELECT e.stream_pos, e.room_id,
                    (SELECT n.content ->> 'name' FROM chat_current_state s
                     JOIN chat_events n ON n.event_id = s.event_id
                     WHERE s.room_id = e.room_id AND s.event_type = 'm.room.name' AND s.state_key = '')
             FROM chat_events e WHERE e.stream_pos = ANY($1)",
        )
        .bind(ids)
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, room, room_name)| {
                let room_name = room_name.filter(|name| !name.is_empty());
                ((Kind::Chat.code(), id), Target::Chat { room, room_name })
            })
            .collect())
    }
}
