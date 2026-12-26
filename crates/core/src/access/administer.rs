use acloud_base::ADMINISTER;

use super::Access;
use crate::iam::By;
use crate::{Error, Result};

impl Access {
    pub(super) async fn require_administrator(&self, by: &By<'_>) -> Result<()> {
        match by {
            By::Person(ctx, _) => {
                let mut connection = self.db.acquire().await?;
                Ok(ctx.require(&mut connection, ADMINISTER).await?)
            }
            By::System(_) => Ok(()),
            By::SigningIn(_) => Err(Error::Forbidden),
        }
    }
}
