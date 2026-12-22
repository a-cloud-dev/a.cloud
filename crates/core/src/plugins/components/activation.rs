use crate::error::Result;

use super::{ActiveComponentBinding, ComponentBinding, Plugins};

impl Plugins {
    pub async fn set_component_approval(
        &self,
        binding: ComponentBinding<'_>,
        approved: bool,
    ) -> Result<()> {
        let statement = if approved {
            "INSERT INTO plugin_component_approvals
             (consumer, consumer_digest, provider, provider_digest, interface_id)
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING"
        } else {
            "DELETE FROM plugin_component_approvals
             WHERE (consumer, consumer_digest, provider, provider_digest, interface_id)
                 = ($1, $2, $3, $4, $5)"
        };
        let mut tx = self.db.begin().await?;
        sqlx::query("SELECT id FROM plugins WHERE id IN ($1, $2) ORDER BY id FOR UPDATE")
            .bind(binding.consumer)
            .bind(binding.provider)
            .fetch_all(&mut *tx)
            .await?;
        let changed = sqlx::query(statement)
            .bind(binding.consumer)
            .bind(binding.consumer_digest)
            .bind(binding.provider)
            .bind(binding.provider_digest)
            .bind(binding.interface_id)
            .execute(&mut *tx)
            .await?
            .rows_affected()
            != 0;
        if changed {
            bump_revision(&mut tx, binding.consumer).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn component_activation_revision(&self, consumer: &str) -> Result<Option<i64>> {
        let revision = sqlx::query_scalar(
            "SELECT component_revision FROM plugins WHERE id = $1 AND runtime = 'component'",
        )
        .bind(consumer)
        .fetch_optional(&self.db)
        .await?;
        Ok(revision)
    }

    pub async fn activate_component_binding(
        &self,
        binding: ComponentBinding<'_>,
        expected_revision: i64,
    ) -> Result<bool> {
        let mut tx = self.db.begin().await?;
        sqlx::query("SELECT id FROM plugins WHERE id IN ($1, $2) ORDER BY id FOR UPDATE")
            .bind(binding.consumer)
            .bind(binding.provider)
            .fetch_all(&mut *tx)
            .await?;
        let active = sqlx::query(include_str!("../../../sql/plugins/activate_component.sql"))
            .bind(binding.consumer)
            .bind(binding.consumer_digest)
            .bind(binding.provider)
            .bind(binding.provider_digest)
            .bind(binding.interface_id)
            .bind(expected_revision)
            .execute(&mut *tx)
            .await?
            .rows_affected()
            == 1;
        if active {
            bump_revision(&mut tx, binding.consumer).await?;
        }
        tx.commit().await?;
        Ok(active)
    }

    pub async fn approved_component_binding(
        &self,
        binding: ComponentBinding<'_>,
    ) -> Result<Option<ActiveComponentBinding>> {
        let row = sqlx::query_as(
            "SELECT a.consumer, a.consumer_digest, a.provider, a.provider_digest, a.interface_id,
                    ca.blob_hash AS consumer_blob_hash, pa.blob_hash AS provider_blob_hash,
                    0::bigint AS activation_epoch
             FROM plugin_component_approvals a
             JOIN plugins c ON c.id = a.consumer AND c.runtime = 'component' AND c.enabled
             JOIN plugins p ON p.id = a.provider AND p.runtime = 'component' AND p.enabled
             JOIN plugin_component_artifacts ca ON (ca.plugin_id, ca.digest) = (a.consumer, a.consumer_digest)
             JOIN plugin_component_artifacts pa ON (pa.plugin_id, pa.digest) = (a.provider, a.provider_digest)
             JOIN plugin_component_authorities ct ON ct.id = ca.authority AND ct.trusted
             JOIN plugin_component_authorities pt ON pt.id = pa.authority AND pt.trusted
             WHERE (a.consumer, a.consumer_digest, a.provider, a.provider_digest, a.interface_id)
                 = ($1, $2, $3, $4, $5)",
        )
        .bind(binding.consumer)
        .bind(binding.consumer_digest)
        .bind(binding.provider)
        .bind(binding.provider_digest)
        .bind(binding.interface_id)
        .fetch_optional(&self.db)
        .await?;
        Ok(row)
    }

    pub async fn active_component_manifest(
        &self,
        selected: &ActiveComponentBinding,
    ) -> Result<Option<serde_json::Value>> {
        Ok(sqlx::query_scalar(include_str!(
            "../../../sql/plugins/active_component_manifest.sql"
        ))
        .bind(&selected.consumer)
        .bind(&selected.consumer_digest)
        .bind(&selected.provider)
        .bind(&selected.provider_digest)
        .bind(&selected.interface_id)
        .bind(selected.activation_epoch)
        .fetch_optional(&self.db)
        .await?)
    }

    pub async fn active_component_binding(
        &self,
        consumer: &str,
        interface_id: &str,
    ) -> Result<Option<ActiveComponentBinding>> {
        let row = sqlx::query_as(
            "SELECT consumer, consumer_digest, provider, provider_digest, interface_id,
                    consumer_blob_hash, provider_blob_hash, activation_epoch
             FROM plugin_component_current WHERE consumer = $1 AND interface_id = $2",
        )
        .bind(consumer)
        .bind(interface_id)
        .fetch_optional(&self.db)
        .await?;
        Ok(row)
    }
}

async fn bump_revision(tx: &mut sqlx::PgTransaction<'_>, consumer: &str) -> Result<()> {
    sqlx::query("UPDATE plugins SET component_revision = component_revision + 1 WHERE id = $1")
        .bind(consumer)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
