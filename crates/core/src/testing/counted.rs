use std::cell::Cell;
use std::sync::Once;

use sqlx::PgPool;
use tracing::{Event, Metadata, Subscriber, span};

use super::releases::TestResult;

thread_local! {
    static STATEMENTS: Cell<u64> = const { Cell::new(0) };
}

struct CountStatements;

pub fn count_statements() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let installed = tracing::subscriber::set_global_default(CountStatements);
        assert!(
            installed.is_ok(),
            "another subscriber counts the statements"
        );
    });
}

pub fn statements_so_far() -> u64 {
    STATEMENTS.get()
}

pub async fn assert_statements_are_counted(db: &PgPool) -> TestResult {
    let before = statements_so_far();
    sqlx::query("SELECT 1").execute(db).await?;
    assert!(
        statements_so_far() > before,
        "statements are not being counted"
    );
    Ok(())
}

impl Subscriber for CountStatements {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == "sqlx::query"
    }

    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }

    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}

    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}

    fn event(&self, _: &Event<'_>) {
        STATEMENTS.set(STATEMENTS.get() + 1);
    }

    fn enter(&self, _: &span::Id) {}

    fn exit(&self, _: &span::Id) {}
}
