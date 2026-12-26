use sqlx::PgPool;

mod homes;
mod limits;
pub(crate) mod transfer;
pub(crate) mod txn;

use crate::Result;
use crate::iam::Iam;

#[derive(Clone)]
pub struct Files {
    db: PgPool,
    gate: txn::Gate,
    iam: Iam,
}

impl Files {
    pub(crate) fn new(db: PgPool, iam: Iam) -> Self {
        Self {
            db,
            gate: txn::Gate::default(),
            iam,
        }
    }

    pub(crate) const fn gate(&self) -> &txn::Gate {
        &self.gate
    }

    pub(crate) async fn begin_owner(&self, owner_id: i64) -> Result<txn::Locked> {
        txn::begin_owner(&self.db, &self.gate, owner_id).await
    }
}
