use std::{
    fs::File,
    io::{self, ErrorKind, Read, Write},
    os::unix::fs::MetadataExt,
    path::Path,
};

use blake3::{Hash, Hasher, OUT_LEN};

const NAME_PURPOSE: &str = "a.cloud 2026-12-26 mark of the key in the name of a ready-made app";
const NAME_MARK_BYTES: usize = 8;
const FORMAT: &[u8] = b"a.cloud ready-made app 1\0";
const PART_BYTES: usize = 64 * 1024;
pub(super) const MAX_CODE_BYTES: u64 = 256 * 1024 * 1024;
pub(super) const UNFINISHED: &str = ".new-";

#[derive(Clone, Copy)]
pub(super) struct Subject {
    pub(super) engine: Hash,
    pub(super) package: Hash,
}

impl Subject {
    pub(super) fn file_name(&self, key: &[u8; OUT_LEN]) -> String {
        let mark = Hash::from_bytes(blake3::derive_key(NAME_PURPOSE, key)).to_hex();
        let mark = &mark[..NAME_MARK_BYTES * 2];
        format!("{}-{}-{mark}", self.package.to_hex(), self.engine.to_hex())
    }

    fn mac(&self, key: &[u8; OUT_LEN], length: u64) -> Hasher {
        let mut mac = Hasher::new_keyed(key);
        mac.update(FORMAT);
        mac.update(self.engine.as_bytes());
        mac.update(self.package.as_bytes());
        mac.update(&length.to_le_bytes());
        mac
    }
}

#[derive(Debug, thiserror::Error)]
pub(super) enum Refusal {
    #[error("there is none")]
    Missing,
    #[error("it is damaged or was made for something else")]
    Damaged,
    #[error("the engine refuses it: {0}")]
    Unusable(String),
    #[error("{0}")]
    Io(#[from] io::Error),
}

#[derive(Debug)]
pub(super) struct Checked(File);

impl Checked {
    pub(super) fn file(&self) -> &File {
        &self.0
    }
}

pub(super) fn nameless_file(folder: &Path) -> io::Result<File> {
    without_name(tempfile::tempfile_in(folder)?)
}

fn without_name(file: File) -> io::Result<File> {
    if file.metadata()?.nlink() == 0 {
        return Ok(file);
    }
    Err(io::Error::other(
        "the file system keeps a name for every file",
    ))
}

pub(super) fn save(
    folder: &Path,
    key: &[u8; OUT_LEN],
    subject: &Subject,
    code: &[u8],
) -> io::Result<()> {
    let mut mac = subject.mac(key, code.len() as u64);
    mac.update(code);
    let mut unfinished = tempfile::Builder::new()
        .prefix(UNFINISHED)
        .tempfile_in(folder)?;
    unfinished.write_all(mac.finalize().as_bytes())?;
    unfinished.write_all(code)?;
    unfinished.persist(folder.join(subject.file_name(key)))?;
    Ok(())
}

pub(super) fn open(
    folder: &Path,
    key: &[u8; OUT_LEN],
    subject: &Subject,
) -> Result<Checked, Refusal> {
    let path = folder.join(subject.file_name(key));
    let found = path
        .symlink_metadata()
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound => Refusal::Missing,
            _ => Refusal::Io(error),
        })?;
    let length = found
        .len()
        .checked_sub(OUT_LEN as u64)
        .filter(|length| found.is_file() && (1..=MAX_CODE_BYTES).contains(length))
        .ok_or(Refusal::Damaged)?;
    let mut source = File::open(&path)?;
    let mut given = [0; OUT_LEN];
    source.read_exact(&mut given).map_err(cut_off)?;
    let mut copy = nameless_file(folder)?;
    let mut mac = subject.mac(key, length);
    copy_part_by_part(&mut source.take(length), &mut copy, &mut mac)?;
    if mac.finalize() != Hash::from_bytes(given) {
        return Err(Refusal::Damaged);
    }
    Ok(Checked(copy))
}

fn cut_off(error: io::Error) -> Refusal {
    match error.kind() {
        ErrorKind::UnexpectedEof => Refusal::Damaged,
        _ => Refusal::Io(error),
    }
}

fn copy_part_by_part(source: &mut impl Read, copy: &mut File, mac: &mut Hasher) -> io::Result<()> {
    let mut part = vec![0; PART_BYTES];
    loop {
        let count = source.read(&mut part)?;
        if count == 0 {
            return Ok(());
        }
        mac.update(&part[..count]);
        copy.write_all(&part[..count])?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_that_still_has_a_name_is_refused() {
        let folder = tempfile::tempdir().unwrap();

        assert!(without_name(File::create(folder.path().join("copy")).unwrap()).is_err());
        assert!(nameless_file(folder.path()).is_ok());
    }
}
