use acloud_people::By;
use serde_json::json;
use sqlx::PgConnection;

use crate::audit::record_by;
use crate::error::{Error, Result};
use crate::resources::FORGET;

pub const FORGET_MET: &str = "DELETE FROM plugin_people WHERE plugin_id = $1";
pub const FORGET_PENDING: &str = "DELETE FROM plugin_rights_pending WHERE plugin_id = $1";
const INSTALLED: &str = "SELECT EXISTS (SELECT 1 FROM plugins WHERE id = $1)";

pub async fn forget_app(tx: &mut PgConnection, app: &str, by: &By<'_>) -> Result<()> {
    let administrator = by.administering(tx).await?;
    let is_installed: bool = sqlx::query_scalar(INSTALLED)
        .bind(app)
        .fetch_one(&mut *tx)
        .await?;
    if is_installed {
        return Err(Error::Conflict("remove the app first".into()));
    }
    let gone = sqlx::query(FORGET).bind(app).execute(&mut *tx).await?;
    sqlx::query(FORGET_MET).bind(app).execute(&mut *tx).await?;
    sqlx::query(FORGET_PENDING)
        .bind(app)
        .execute(&mut *tx)
        .await?;
    let details = json!({"resources": gone.rows_affected()});
    record_by(tx, administrator, "component.forget_access", app, details).await?;
    Ok(())
}
