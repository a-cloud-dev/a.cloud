use acloud_base::{Attempts, Error, Held, Result};
use acloud_people::By;
use acloud_people::managers::Ability;
use acloud_rights::audit::record_by;
use serde_json::json;

use super::{NewSecret, Secrets};

const WRONG_PER_HOUR: Attempts = Attempts::new(10, 3_600);

impl Secrets {
    pub async fn is_stored(
        &self,
        at: (&str, &str, &str),
        new: &NewSecret,
        by: &By<'_>,
    ) -> Result<bool> {
        let (tenant, plugin, name) = at;
        let mut tx = self.db.begin().await?;
        let managing = by.managing(&mut tx, Ability::WriteApps).await?;
        let lesser = managing
            .reach
            .filter(|reach| !reach.may(Ability::ApproveApps));
        let Some(reach) = lesser else {
            let is_same = self.holds(&mut tx, at, new).await?;
            tx.commit().await?;
            return Ok(is_same);
        };
        let key = format!("app-secret|{}|{tenant}|{plugin}|{name}", reach.manager);
        let held = WRONG_PER_HOUR.hold(&mut tx, &key).await?;
        let is_same = held == Held::Open && self.holds(&mut tx, at, new).await?;
        if held == Held::JustOver {
            let details = json!({ "scope": tenant, "name": name });
            let action = "component.secret.guessed";
            record_by(&mut tx, managing.by, action, plugin, details).await?;
        }
        if !is_same && held != Held::Over {
            Attempts::one_more(&mut tx, &key).await?;
        }
        tx.commit().await?;
        if held == Held::Open {
            Ok(is_same)
        } else {
            Err(Error::Throttled)
        }
    }
}
