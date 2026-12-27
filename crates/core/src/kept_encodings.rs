use std::collections::HashMap;

use acloud_apps::{KeptEncoding, StoredAsset, kept_encodings};
use acloud_base::Result;
use acloud_files::blobs::{Blobs, Presence, hold, release};

use crate::Cloud;

type Encoding = Option<(String, i64)>;

pub struct KeptEncodings(HashMap<(String, String), Encoding>);

impl KeptEncodings {
    pub async fn of(cloud: &Cloud, assets: &[&StoredAsset]) -> Result<Self> {
        let mut tx = cloud.base.begin();
        let c = tx.conn().await?;
        let found = kept_encodings(c, assets).await?;
        hold(c, &names(&found)).await?;
        let still = kept_encodings(c, assets).await?;
        release(c, &names(&still)).await?;
        tx.commit().await?;
        let mut kept = HashMap::new();
        for row in still {
            let encoding = row.br_blob_hash.zip(row.br_size);
            if is_stored(&cloud.blobs, &encoding).await {
                kept.insert((row.blob_hash, row.media_type), encoding);
            }
        }
        Ok(Self(kept))
    }

    pub fn find(&self, asset: &StoredAsset) -> Option<&Encoding> {
        self.0
            .get(&(asset.blob_hash.clone(), asset.media_type.clone()))
    }
}

fn names(rows: &[KeptEncoding]) -> Vec<&str> {
    rows.iter()
        .filter_map(|row| row.br_blob_hash.as_deref())
        .collect()
}

async fn is_stored(blobs: &Blobs, encoding: &Encoding) -> bool {
    let Some((hash, size)) = encoding else {
        return true;
    };
    match blobs.presence(hash).await {
        Presence::File { size: found, .. } => i64::try_from(found) == Ok(*size),
        Presence::Remote => true,
        Presence::Absent | Presence::Unknown => false,
    }
}
