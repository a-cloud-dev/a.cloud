use acloud_runtime::{Fault, FaultKind, Val};

use crate::blobs::wire::shown;
use crate::convert::{malformed, optional, optional_text, record, string, text};
use crate::fault;
use crate::files::wire::{Call, entry, micros};
use crate::{Asking, ChangePage, FilePage, Reader, Reading, ReadingState};

fn strings(found: Vec<String>) -> Val {
    Val::List(found.into_iter().map(string).collect())
}

fn state(state: ReadingState) -> Val {
    let name = match state {
        ReadingState::NotAsked => "not-asked",
        ReadingState::Refused => "refused",
        ReadingState::Given => "given",
        ReadingState::SwitchedOff => "switched-off",
    };
    Val::Enum(name.to_owned())
}

fn reading(found: Reading) -> Val {
    record(vec![
        ("state", state(found.state)),
        ("kinds", strings(found.kinds)),
        ("with-shared", Val::Bool(found.with_shared)),
        ("since", optional(found.since.map(micros))),
    ])
}

fn readers(found: Vec<Reader>, next: Option<String>) -> Val {
    let found = found
        .into_iter()
        .map(|reader| {
            record(vec![
                ("person", string(reader.person_id.to_string())),
                ("kinds", strings(reader.kinds)),
                ("with-shared", Val::Bool(reader.with_shared)),
                ("since", micros(reader.given_at)),
            ])
        })
        .collect();
    record(vec![
        ("readers", Val::List(found)),
        ("next", optional(next.map(string))),
    ])
}

fn page(found: FilePage) -> Val {
    record(vec![
        (
            "entries",
            Val::List(found.entries.into_iter().map(entry).collect()),
        ),
        ("next", optional(found.next.map(string))),
    ])
}

fn changes(found: ChangePage) -> Val {
    let gone = found.gone.into_iter().map(|node| node.to_string());
    record(vec![
        (
            "changed",
            Val::List(found.changed.into_iter().map(entry).collect()),
        ),
        ("gone", strings(gone.collect())),
        ("cursor", string(found.cursor)),
        ("more", Val::Bool(found.more)),
        ("anew", Val::Bool(found.anew)),
    ])
}

impl Call<'_> {
    pub(super) async fn of_kind(self, function: &str, args: &[Val]) -> Result<Val, Fault> {
        let drive = &self.capabilities.drive;
        let by = self.invocation;
        Ok(match (function, args) {
            ("reading", [person]) => {
                let person = optional_text(person)?;
                reading(drive.reading(by, person).await.map_err(fault)?)
            }
            ("readers", [after, Val::U32(limit)]) => {
                let (found, next) = drive
                    .readers(by, optional_text(after)?, *limit)
                    .await
                    .map_err(fault)?;
                readers(found, next)
            }
            (
                "mine",
                [
                    person,
                    kind,
                    after,
                    Val::U32(limit),
                    Val::Bool(is_newest_first),
                ],
            ) => {
                let asking = Asking {
                    kind: text(kind)?,
                    after: optional_text(after)?,
                    limit: *limit,
                    is_newest_first: *is_newest_first,
                };
                let person = optional_text(person)?;
                page(drive.mine(by, person, asking).await.map_err(fault)?)
            }
            ("changes", [person, cursor, Val::U32(limit)]) => {
                if self.in_transaction {
                    return Err(Fault::new(FaultKind::Invalid, "not inside a transaction"));
                }
                let asked = (optional_text(cursor)?, *limit);
                let person = optional_text(person)?;
                changes(drive.changes(by, person, asked).await.map_err(fault)?)
            }
            ("still", [person, Val::List(ids)]) => {
                let ids = ids.iter().map(text).collect::<Result<Vec<_>, _>>()?;
                let ids: Vec<String> = ids.into_iter().map(str::to_owned).collect();
                let person = optional_text(person)?;
                let found = drive.still(by, person, &ids).await;
                strings(found.map_err(fault)?)
            }
            ("open-for", [person, id]) => shown(
                drive
                    .open_for(by, text(person)?, text(id)?, self.blobs)
                    .await
                    .map_err(fault)?,
            ),
            _ => return self.of_one(function, args).await,
        })
    }

    async fn of_one(self, function: &str, args: &[Val]) -> Result<Val, Fault> {
        let drive = &self.capabilities.drive;
        let by = self.invocation;
        Ok(match (function, args) {
            ("picture", [person, id]) => {
                let person = optional_text(person)?;
                let drawn = drive.picture(by, person, text(id)?).await;
                let bytes = drawn.map_err(fault)?.into_iter();
                Val::List(bytes.map(Val::U8).collect())
            }
            _ => return Err(malformed()),
        })
    }
}
