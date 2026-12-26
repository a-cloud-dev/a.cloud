use std::collections::BTreeMap;

use acloud_base::{Result, Tx};
use acloud_search::Trail;
use async_trait::async_trait;

use crate::identity::{NewAuditEvent, Outcome, record_audit_in};

pub(super) struct AuditTrail;

#[async_trait]
impl Trail for AuditTrail {
    async fn configured(
        &self,
        tx: &mut Tx,
        admin: i64,
        details: BTreeMap<String, String>,
    ) -> Result<()> {
        let event = NewAuditEvent {
            actor_id: Some(admin),
            actor_name: String::new(),
            action: "search.embeddings.configure".to_owned(),
            outcome: Outcome::Ok,
            object_type: "search".to_owned(),
            object_id: "embeddings".to_owned(),
            object_label: String::new(),
            ip: String::new(),
            user_agent: String::new(),
            details,
        };
        record_audit_in(tx.conn().await?, event).await?;
        Ok(())
    }
}
