use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use crate::error::{PluginError, Result};

use super::sanitize_entry_path;

pub const MAX_PACKAGE_COMPRESSED: usize = 64 * 1024 * 1024;
const MAX_ASSET_BYTES: u64 = 32 * 1024 * 1024;
const MAX_ASSETS_BYTES: u64 = 128 * 1024 * 1024;
const MAX_OTHER_BYTES: u64 = 48 * 1024 * 1024;
const MAX_ENTRIES: usize = 2048;
const HEADERS_PER_ENTRY: u64 = 2048;

#[derive(Default)]
struct Budget {
    assets: u64,
    other: u64,
}

impl Budget {
    fn spend(&mut self, path: &str, size: u64) -> Result<()> {
        if path.starts_with("assets/") {
            self.assets = self.assets.saturating_add(size);
            if size > MAX_ASSET_BYTES || self.assets > MAX_ASSETS_BYTES {
                return Err(refused(
                    "an asset is larger than 32 MiB or all assets exceed 128 MiB",
                ));
            }
            return Ok(());
        }
        self.other = self.other.saturating_add(size);
        if self.other > MAX_OTHER_BYTES {
            return Err(refused("the package without its assets exceeds 48 MiB"));
        }
        Ok(())
    }
}

fn refused(reason: &str) -> PluginError {
    PluginError::InvalidPackage(reason.to_owned())
}

fn broken(error: std::io::Error) -> PluginError {
    PluginError::InvalidPackage(format!("decompression failed: {error}"))
}

pub(super) fn extract_files(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>> {
    let decoder = zstd::Decoder::new(Cursor::new(bytes)).map_err(broken)?;
    let longest = MAX_ASSETS_BYTES + MAX_OTHER_BYTES + MAX_ENTRIES as u64 * HEADERS_PER_ENTRY;
    let mut archive = tar::Archive::new(decoder.take(longest));
    let mut files = BTreeMap::new();
    let mut budget = Budget::default();
    for (count, entry) in archive.entries().map_err(broken)?.enumerate() {
        if count >= MAX_ENTRIES {
            return Err(refused("package contains too many files"));
        }
        let mut entry = entry.map_err(broken)?;
        let path = entry.path().map_err(broken)?.to_string_lossy().into_owned();
        let size = entry.size();
        budget.spend(path.trim_start_matches("./"), size)?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let clean = sanitize_entry_path(&path)?;
        let mut content = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
        entry.read_to_end(&mut content).map_err(broken)?;
        if files.insert(clean, content).is_some() {
            return Err(refused("duplicate archive entry"));
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::super::build_acpkg;
    use super::*;

    fn refusal(files: &[(&str, &[u8])]) -> Option<String> {
        let package = build_acpkg("id = 'demo'", files).ok()?;
        extract_files(&package).err().map(|error| error.to_string())
    }

    #[test]
    fn an_asset_and_all_assets_have_their_own_limit() {
        let large = vec![0_u8; usize::try_from(MAX_ASSET_BYTES).unwrap_or(0) + 1];
        let fits = &large[1..];
        assert_eq!(refusal(&[("assets/engine.wasm", fits)]), None);
        assert!(
            refusal(&[("assets/engine.wasm", &large)]).is_some_and(|text| text.contains("32 MiB"))
        );
        let five = [
            ("assets/1.bin", fits),
            ("assets/2.bin", fits),
            ("assets/3.bin", fits),
            ("assets/4.bin", fits),
            ("assets/5.bin", fits),
        ];
        assert!(refusal(&five).is_some_and(|text| text.contains("128 MiB")));
    }

    #[test]
    fn what_is_not_an_asset_stays_as_small_as_before() {
        let large = vec![0_u8; usize::try_from(MAX_OTHER_BYTES).unwrap_or(0)];
        assert!(refusal(&[("component.wasm", &large)]).is_some_and(|text| text.contains("48 MiB")));
    }
}
