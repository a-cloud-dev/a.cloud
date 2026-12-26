use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, calls};

calls! { pub(crate) enum TransactionCall {
    reading "begin" => Begin {},
    reading "commit" => Commit {},
    reading "rollback" => Rollback {},
    reading "savepoint" => Savepoint {},
    reading "release-savepoint" => ReleaseSavepoint {},
    reading "rollback-to-savepoint" => RollbackToSavepoint {},
} }

pub(crate) struct Transactions;

#[async_trait]
impl Capability for Transactions {
    const ABOUT: About = About {
        name: "transactions",
        wit: include_str!("../../wit/transactions.wit"),
    };
    type Call = TransactionCall;

    async fn call(&self, turn: &mut Turn<'_>, call: TransactionCall) -> Answer {
        let session = &mut *turn.transaction;
        match call {
            TransactionCall::Begin {} => session.begin().await,
            TransactionCall::Commit {} => session.commit().await,
            TransactionCall::Rollback {} => session.rollback().await,
            TransactionCall::Savepoint {} => session.savepoint().await,
            TransactionCall::ReleaseSavepoint {} => session.release_savepoint().await,
            TransactionCall::RollbackToSavepoint {} => session.rollback_to_savepoint().await,
        }?;
        Ok(None)
    }
}
