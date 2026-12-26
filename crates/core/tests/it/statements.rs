use std::cell::Cell;
use std::sync::Once;

use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

thread_local! {
    static STATEMENTS: Cell<usize> = const { Cell::new(0) };
}

static COUNTING: Once = Once::new();

struct Statements;

pub fn count() {
    COUNTING.call_once(|| {
        tracing::subscriber::set_global_default(Statements).unwrap();
        tracing::callsite::rebuild_interest_cache();
    });
    STATEMENTS.set(0);
}

pub fn taken() -> usize {
    STATEMENTS.replace(0)
}

impl Subscriber for Statements {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == "sqlx::query"
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, _: &Event<'_>) {
        STATEMENTS.set(STATEMENTS.get() + 1);
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}
