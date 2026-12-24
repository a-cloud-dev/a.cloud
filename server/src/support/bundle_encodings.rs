use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use bytes::Bytes;
use flate2::Compression;
use flate2::write::GzEncoder;
use tokio::sync::OnceCell;

use crate::services::store::brotli_of;

const KEPT_BUNDLES: usize = 64;

type Slot = Arc<OnceCell<Encodings>>;

static KEPT: LazyLock<Mutex<HashMap<String, Slot>>> = LazyLock::new(Mutex::default);

#[derive(Clone)]
pub struct Encodings {
    plain: Bytes,
    brotli: Bytes,
    gzip: Bytes,
}

impl Encodings {
    fn of(plain: Vec<u8>) -> std::io::Result<Self> {
        let mut gzip = GzEncoder::new(Vec::new(), Compression::best());
        gzip.write_all(&plain)?;
        Ok(Self {
            brotli: brotli_of(&plain)?.into(),
            gzip: gzip.finish()?.into(),
            plain: plain.into(),
        })
    }

    pub fn chosen(&self, accepts: impl Fn(&str) -> bool) -> (Bytes, Option<&'static str>) {
        if accepts("br") {
            (self.brotli.clone(), Some("br"))
        } else if accepts("gzip") {
            (self.gzip.clone(), Some("gzip"))
        } else {
            (self.plain.clone(), None)
        }
    }
}

fn slot(digest: &str) -> Slot {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if kept.len() >= KEPT_BUNDLES && !kept.contains_key(digest) {
        kept.clear();
    }
    kept.entry(digest.to_owned()).or_default().clone()
}

pub async fn kept(digest: &str, plain: Vec<u8>) -> std::io::Result<Encodings> {
    let slot = slot(digest);
    let encodings = slot.get_or_try_init(|| async {
        tokio::task::spawn_blocking(move || Encodings::of(plain)).await?
    });
    encodings.await.cloned()
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    fn unpacked(coding: Option<&str>, bytes: &[u8]) -> Vec<u8> {
        let mut plain = Vec::new();
        match coding {
            Some("br") => brotli::Decompressor::new(bytes, 4096).read_to_end(&mut plain),
            Some("gzip") => flate2::read::GzDecoder::new(bytes).read_to_end(&mut plain),
            _ => plain.write_all(bytes).map(|()| bytes.len()),
        }
        .expect("readable");
        plain
    }

    #[tokio::test]
    async fn every_browser_gets_the_same_script_as_small_as_it_reads() {
        let script = "export const page = () => 'a page';\n"
            .repeat(200)
            .into_bytes();
        let kept = kept("readable", script.clone()).await.expect("compressed");

        for (accepted, coding) in [
            (&["gzip", "br"][..], Some("br")),
            (&["gzip"][..], Some("gzip")),
            (&[][..], None),
        ] {
            let (body, chosen) = kept.chosen(|name| accepted.contains(&name));
            assert_eq!(chosen, coding);
            assert_eq!(unpacked(chosen, &body), script);
            assert_eq!(body.len() < script.len() / 2, coding.is_some());
        }
    }

    #[tokio::test]
    async fn a_bundle_is_compressed_once() {
        let first = kept("once", vec![b'a'; 4000]).await.expect("compressed");
        let again = kept("once", vec![b'a'; 4000]).await.expect("compressed");

        assert_eq!(
            first.chosen(|_| true).0.as_ptr(),
            again.chosen(|_| true).0.as_ptr()
        );
    }
}
