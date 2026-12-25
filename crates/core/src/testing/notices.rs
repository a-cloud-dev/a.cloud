use acloud_base::Db;
use acloud_base::notices::{Notice, Received, notify, received, unread as count};

use crate::Result;

pub async fn tell(db: &Db, person: i64, notice: &Notice<'_>) -> Result<Option<i64>> {
    let mut tx = db.begin();
    notify(&mut tx, &[person], notice).await?;
    tx.commit().await?;
    Ok(listed(db, person, None)
        .await?
        .first()
        .map(|notice| notice.id))
}

pub async fn unread(db: &Db, person: i64) -> Result<i64> {
    count(&mut *db.connection().await?, person).await
}

pub async fn listed(db: &Db, person: i64, language: Option<&str>) -> Result<Vec<Received>> {
    received(&mut *db.connection().await?, person, 20, language).await
}
