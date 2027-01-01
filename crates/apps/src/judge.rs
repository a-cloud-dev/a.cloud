use sqlx::PgConnection;

use super::artifacts::{
    ComponentArtifact, ComponentStaging, is_removed, require_known_publisher, require_same_source,
    staged_by, version_is_taken,
};
use super::authors::require_known_author;
use super::claims::require_free;
use super::door::Entered;
use super::error::ComponentError;
use super::reach::require_known_reach;
use super::staging_checks::check_declared;
use super::trust::trusts;
use super::withdrawals::refuse_offered;

const IS_BUILT_IN: &str =
    "SELECT EXISTS (SELECT 1 FROM plugins WHERE id = $1 AND runtime <> 'component')";

pub(super) async fn require_welcome(
    c: &mut PgConnection,
    staging: &ComponentStaging<'_>,
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    let artifact = staging.artifact;
    require_known_reach(c, staging, entered).await?;
    require_same_source(c, staging).await?;
    refuse_offered(c, staging).await?;
    if let Some(authority) = staged_by(c, artifact).await? {
        return admitted(authority == artifact.authority);
    }
    admitted(!version_is_taken(c, artifact).await?)?;
    check_declared(staging)?;
    admitted(trusts(c, artifact.authority).await?)?;
    require_known_publisher(c, artifact).await?;
    admitted(!is_built_in(c, artifact).await?)?;
    let was_removed = is_removed(c, artifact).await?;
    require_known_author(c, staging, was_removed).await?;
    require_free(c, artifact.plugin_id, staging.manifest).await
}

fn admitted(is_admitted: bool) -> Result<(), ComponentError> {
    if is_admitted {
        Ok(())
    } else {
        Err(ComponentError::AdmissionRefused)
    }
}

async fn is_built_in(
    c: &mut PgConnection,
    artifact: ComponentArtifact<'_>,
) -> Result<bool, ComponentError> {
    let found = sqlx::query_scalar(IS_BUILT_IN).bind(artifact.plugin_id);
    Ok(found.fetch_one(c).await?)
}
