use super::Ground;
use crate::cluster::apps::{heard, say, talk_with};
use crate::cluster::people::Person;
use crate::cluster::place::{Door, address, origin};
use crate::error::{Error, Result};
use crate::smoke::steps::status_error;
use crate::smoke::{expect, pattern, unique};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, sleep};
use std::time::Duration;

const WRITERS: usize = 6;
const FIRST_WRITER: usize = 10;
const BEFORE: Duration = Duration::from_secs(4);
const AFTER: Duration = Duration::from_secs(15);
const FILE_BYTES: usize = 300 * 1024;
const PIECES: usize = 4;
const PIECE_BYTES: usize = 6 * 1024 * 1024;
const WORDS: usize = 24;
const TRIES: usize = 20;

struct Written {
    writer: Person,
    files: Vec<(i64, Vec<u8>)>,
}

pub fn changes(ground: &Ground) -> Result<String> {
    let dying = ground.servers[ground.servers.len() - 1];
    let is_over = AtomicBool::new(false);
    let is_over = &is_over;
    let (written, talked) = thread::scope(|scope| {
        let writing: Vec<_> = (0..WRITERS)
            .map(|place| scope.spawn(move || write_files(ground, FIRST_WRITER + place, is_over)))
            .collect();
        let talking = scope.spawn(|| write_words(ground));
        sleep(BEFORE);
        let killed = ground.compose.kill(dying);
        sleep(AFTER);
        is_over.store(true, Ordering::Relaxed);
        let written = writing
            .into_iter()
            .map(|one| one.join().unwrap_or_else(|_| Err(broken())))
            .collect::<Result<Vec<Written>>>();
        let talked = talking.join().unwrap_or_else(|_| Err(broken()));
        killed.and(Ok((written?, talked?)))
    })?;
    let counted = verify(ground, &written);
    ground.compose.start(dying)?;
    let files = counted?;
    Ok(format!(
        "{files} files and {talked} messages, all there, none twice"
    ))
}

fn broken() -> Error {
    Error::new("a writer ended early")
}

fn write_files(ground: &Ground, number: usize, is_over: &AtomicBool) -> Result<Written> {
    let mut writer = ground.person(number)?;
    let folder = writer.own_folder()?;
    let mark = unique();
    let mut files = Vec::new();
    let mut turn = 0_u64;
    while !is_over.load(Ordering::Relaxed) {
        let mut bytes = pattern(FILE_BYTES);
        bytes[..8].copy_from_slice(&turn.to_le_bytes());
        let name = format!("kept-{mark}-{turn}.bin");
        if let Ok(id) = writer.put_file(Door::Front, folder, &name, bytes.clone()) {
            files.push((id, bytes));
        }
        turn += 1;
    }
    Ok(Written { writer, files })
}

fn verify(ground: &Ground, written: &[Written]) -> Result<usize> {
    let mut lost = 0;
    let mut kept = 0;
    for one in written {
        for (id, bytes) in &one.files {
            let mut client = one.writer.at(ground.door(0));
            let path = format!("/files/{id}/content");
            let reply = client.send("GET", &path, &[], Vec::new())?;
            if reply.status == 200 && reply.body == *bytes {
                kept += 1;
            } else {
                lost += 1;
            }
        }
    }
    expect(kept > 0, || "nothing could be written at all".to_owned())?;
    expect(lost == 0, || {
        format!(
            "{lost} of {} confirmed files are gone or different",
            kept + lost
        )
    })?;
    Ok(kept)
}

fn write_words(ground: &Ground) -> Result<usize> {
    let host = ground.person(1)?;
    let guest = ground.person(2)?;
    let mark = unique();
    let room = talk_with(&host, &[&guest], &mark)?;
    for number in 0..WORDS {
        let text = format!("{mark} {number}");
        let key = format!("{mark}-{number}");
        let mut tries = 0;
        while let Err(error) = say(&host, Door::Front, &room, &text, &key) {
            tries += 1;
            if tries == TRIES {
                return Err(error);
            }
            sleep(Duration::from_millis(500));
        }
        sleep(Duration::from_millis(300));
    }
    let mut counted: BTreeMap<String, usize> = BTreeMap::new();
    for text in heard(&guest, ground.door(0), &room)? {
        *counted.entry(text).or_default() += 1;
    }
    let wrong = (0..WORDS)
        .filter(|number| counted.get(&format!("{mark} {number}")) != Some(&1))
        .count();
    expect(wrong == 0, || {
        format!("{wrong} of {WORDS} messages are missing or there twice")
    })?;
    Ok(WORDS)
}

pub fn upload(ground: &Ground) -> Result<String> {
    let mut person = ground.person(3)?;
    let mut sync = person.for_syncing()?;
    let whole = pattern(PIECES * PIECE_BYTES);
    let total = whole.len().to_string();
    let folder = format!("/remote.php/dav/uploads/{}/proof-{}", person.name, unique());
    let target = format!("/remote.php/dav/files/{}/across.bin", person.name);
    let destination = format!("{}{target}", origin());
    let headers = [
        ("Destination", destination.as_str()),
        ("OC-Total-Length", total.as_str()),
    ];
    let first = ground.servers[ground.servers.len() - 1];
    let mut at = |door: Door, method: &str, path: &str, bytes: Vec<u8>| {
        sync = sync.elsewhere(&address(door));
        sync.send(method, path, &headers, bytes)
    };
    let begun = at(Door::Server(first), "MKCOL", &folder, Vec::new())?;
    expect(begun.status == 201, || status_error("MKCOL", &begun))?;
    for (place, piece) in whole.chunks(PIECE_BYTES).enumerate() {
        let door = match place {
            0 | 1 => Door::Server(first),
            _ => ground.door(place),
        };
        if place == 2 {
            ground.compose.kill(first)?;
        }
        let door = if door == Door::Server(first) && place > 1 {
            ground.door(0)
        } else {
            door
        };
        let path = format!("{folder}/{:05}", place + 1);
        let put = at(door, "PUT", &path, piece.to_vec())?;
        expect(matches!(put.status, 201 | 204), || {
            status_error("PUT of a piece", &put)
        })?;
    }
    let ended = at(
        ground.door(0),
        "MOVE",
        &format!("{folder}/.file"),
        Vec::new(),
    )?;
    expect(matches!(ended.status, 201 | 204), || {
        status_error("MOVE", &ended)
    })?;
    ground.compose.start(first)?;
    let read = at(Door::Server(first), "GET", &target, Vec::new())?;
    expect(read.status == 200 && read.body == whole, || {
        "the file differs from its pieces".to_owned()
    })?;
    Ok("the first server died after half of the pieces".to_owned())
}
