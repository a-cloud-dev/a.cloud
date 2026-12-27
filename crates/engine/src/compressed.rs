use std::sync::{Arc, LazyLock};

use acloud_apps::{ComponentPage, StoredAsset, brotli_of};
use acloud_base::{Error, Result};
use acloud_core::{Cloud, KeptEncodings};
use bytes::Bytes;
use futures_util::future::try_join_all;
use tokio::sync::Semaphore;

const WORTH_COMPRESSING: usize = 1024;
const PART_OF_THE_CORES: usize = 2;

static SEATS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    Arc::new(Semaphore::new(seats_of(cores)))
});

pub struct Compressed {
    pub page: ComponentPage,
    pub files: Vec<Bytes>,
    pub new: usize,
}

pub async fn compressed(
    cloud: &Cloud,
    mut page: ComponentPage,
    mut files: Vec<Bytes>,
) -> Result<Compressed> {
    let mut worth: Vec<(&mut StoredAsset, Bytes)> = page
        .assets
        .iter_mut()
        .zip(&files)
        .filter(|(asset, bytes)| is_worth(&asset.media_type, bytes))
        .map(|(asset, bytes)| (asset, bytes.clone()))
        .collect();
    let asked: Vec<&StoredAsset> = worth.iter().map(|(asset, _)| &**asset).collect();
    let kept = KeptEncodings::of(cloud, &asked).await?;
    worth.retain_mut(|(asset, _)| match kept.find(asset) {
        Some(encoding) => {
            asset.br.clone_from(encoding);
            false
        }
        None => true,
    });
    let new = worth.len();
    let smaller = try_join_all(worth.iter().map(|(_, bytes)| smaller(bytes.clone()))).await?;
    for ((asset, _), smaller) in worth.into_iter().zip(smaller) {
        let Some(smaller) = smaller else {
            continue;
        };
        asset.br = Some((
            blake3::hash(&smaller).to_hex().to_string(),
            i64::try_from(smaller.len()).unwrap_or(i64::MAX),
        ));
        files.push(smaller.into());
    }
    Ok(Compressed { page, files, new })
}

fn seats_of(cores: usize) -> usize {
    (cores / PART_OF_THE_CORES).max(1)
}

fn is_worth(media_type: &str, bytes: &[u8]) -> bool {
    let is_compressed_already = media_type.starts_with("image/") && media_type != "image/svg+xml"
        || matches!(media_type, "font/woff" | "font/woff2");
    !is_compressed_already && bytes.len() >= WORTH_COMPRESSING
}

async fn smaller(bytes: Bytes) -> Result<Option<Vec<u8>>> {
    let seat = SEATS
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| Error::WorkerStopped)?;
    let working = tokio::task::spawn_blocking(move || {
        let _seat = seat;
        let compressed = brotli_of(&bytes)?;
        Ok((compressed.len() < bytes.len() / 10 * 9).then_some(compressed))
    });
    working.await.map_err(|_| Error::WorkerStopped)?
}

#[cfg(test)]
mod tests {
    use super::seats_of;

    #[test]
    fn half_of_the_cores_stay_free_for_everybody_else() {
        assert_eq!([1, 2, 3, 10].map(seats_of), [1, 1, 1, 5]);
    }
}
