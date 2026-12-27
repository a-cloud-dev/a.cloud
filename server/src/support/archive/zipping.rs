use std::io::{Result, Write};
use std::sync::{Arc, Mutex, PoisonError};

use bytes::Bytes;
use zip::write::{SimpleFileOptions, StreamWriter};
use zip::{CompressionMethod, ZipWriter};

const LARGE: u64 = u32::MAX as u64;

#[derive(Clone, Default)]
struct Outbox(Arc<Mutex<Vec<u8>>>);

impl Outbox {
    fn with<T>(&self, act: impl FnOnce(&mut Vec<u8>) -> T) -> T {
        act(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Write for Outbox {
    fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        self.with(|waiting| waiting.write(bytes))
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

pub struct Zipping {
    zip: ZipWriter<StreamWriter<Outbox>>,
    outbox: Outbox,
}

impl Default for Zipping {
    fn default() -> Self {
        let outbox = Outbox::default();
        Self {
            zip: ZipWriter::new_stream(outbox.clone()),
            outbox,
        }
    }
}

impl Zipping {
    pub fn folder(&mut self, path: &str) -> Result<()> {
        Ok(self.zip.add_directory(format!("{path}/"), options(0))?)
    }

    pub fn file(&mut self, path: &str, size: u64) -> Result<()> {
        Ok(self.zip.start_file(path, options(size))?)
    }

    pub fn text(&mut self, path: &str) -> Result<()> {
        let options = options(0).compression_method(CompressionMethod::Deflated);
        Ok(self.zip.start_file(path, options)?)
    }

    pub fn content(&mut self, bytes: &[u8]) -> Result<()> {
        self.zip.write_all(bytes)
    }

    pub fn waiting(&self) -> usize {
        self.outbox.with(|waiting| waiting.len())
    }

    pub fn take(&self) -> Bytes {
        self.outbox.with(std::mem::take).into()
    }

    pub fn finish(self) -> Result<Bytes> {
        self.zip.finish()?;
        Ok(self.outbox.with(std::mem::take).into())
    }
}

fn options(size: u64) -> SimpleFileOptions {
    SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .large_file(size >= LARGE)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};

    use super::*;

    const ZIP64_FIELD: [u8; 4] = [1, 0, 16, 0];
    const ZIP64_END: &[u8] = b"PK\x06\x06";
    const DESCRIPTOR: &[u8] = b"PK\x07\x08";

    fn position(bytes: &[u8], mark: &[u8]) -> Option<usize> {
        bytes.windows(mark.len()).position(|window| window == mark)
    }

    #[test]
    fn more_entries_than_the_old_format_counts_are_all_found() -> anyhow::Result<()> {
        let mut zipping = Zipping::default();
        for number in 0..70_000 {
            zipping.file(&format!("{number}.txt"), 1)?;
            zipping.content(b"x")?;
        }

        let bytes = zipping.finish()?;

        assert!(position(&bytes, ZIP64_END).is_some());
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
        assert_eq!(archive.len(), 70_000);
        let mut text = String::new();
        archive.by_name("69999.txt")?.read_to_string(&mut text)?;
        assert_eq!(text, "x");
        Ok(())
    }

    #[test]
    fn only_a_file_too_large_for_the_old_format_has_the_large_sizes() -> anyhow::Result<()> {
        for (size, is_large) in [(LARGE - 1, false), (LARGE, true)] {
            let mut zipping = Zipping::default();
            zipping.file("film.bin", size)?;
            zipping.content(b"only the start")?;

            let bytes = zipping.finish()?;

            assert_eq!(position(&bytes, &ZIP64_FIELD).is_some(), is_large);
            let sizes = position(&bytes, DESCRIPTOR).map(|at| at + 8);
            let width = if is_large { 16 } else { 8 };
            let next = sizes.and_then(|at| bytes.get(at + width..at + width + 4));
            assert_eq!(next, Some(b"PK\x01\x02".as_slice()));
        }
        Ok(())
    }
}
