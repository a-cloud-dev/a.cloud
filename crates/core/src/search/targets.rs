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
    Mail {
        mailbox: i64,
        thread: i64,
        mailbox_name: String,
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
    pub(super) async fn targets(
        &self,
        user: i64,
        verified: &[Fused],
    ) -> Result<HashMap<(i16, i64), Target>> {
        let file_ids = ids_of(verified, Kind::File);
        let mail_ids = ids_of(verified, Kind::Mail);
        let chat_ids = ids_of(verified, Kind::Chat);
        let (files, mail, chat) = tokio::try_join!(
            self.file_targets(&file_ids),
            self.mail_targets(user, &mail_ids),
            self.chat_targets(&chat_ids),
        )?;
        let mut found = HashMap::with_capacity(files.len() + mail.len() + chat.len());
        found.extend(files);
        found.extend(mail);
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

    async fn mail_targets(&self, user: i64, ids: &[i64]) -> Result<Vec<((i16, i64), Target)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows: Vec<(i64, i64, i64, String)> = sqlx::query_as(
            "SELECT m.id, place.mailbox_id, m.thread_id, place.name FROM mail_messages m
             JOIN LATERAL (SELECT mm.mailbox_id, b.name FROM mail_mailbox_messages mm
                           JOIN mail_mailboxes b ON b.id = mm.mailbox_id
                           WHERE mm.message_id = m.id AND NOT mm.is_deleted AND b.user_id = $2
                             AND (b.role IS NULL OR b.role IN ('inbox', 'sent', 'archive'))
                           ORDER BY mm.mailbox_id LIMIT 1) place ON TRUE
             WHERE m.id = ANY($1) AND m.user_id = $2",
        )
        .bind(ids)
        .bind(user)
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, mailbox, thread, mailbox_name)| {
                (
                    (Kind::Mail.code(), id),
                    Target::Mail {
                        mailbox,
                        thread,
                        mailbox_name,
                    },
                )
            })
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
