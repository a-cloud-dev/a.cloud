#![expect(dead_code)]

mod support;

use std::fmt::Debug;
use std::sync::{Arc, Mutex, PoisonError};

use app::support::Account;
use laravel::testing::prelude::*;
use tracing::field::{Field, Visit};
use tracing::{Event, Metadata, Subscriber, span};

#[derive(Clone, Default)]
struct Statements(Arc<Mutex<Vec<String>>>);

impl Visit for Statements {
    fn record_debug(&mut self, _: &Field, value: &dyn Debug) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("{value:?}"));
    }
}

impl Subscriber for Statements {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == "sqlx::query"
    }

    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }

    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}

    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}

    fn event(&self, event: &Event<'_>) {
        event.record(&mut self.clone());
    }

    fn enter(&self, _: &span::Id) {}

    fn exit(&self, _: &span::Id) {}
}

async fn tables_read(app: &Application, account: &Account, path: &str, only: &[&str]) -> String {
    let page = app
        .get(path)
        .acting_as(account)
        .await
        .assert_ok()
        .assert_inertia()
        .clone();
    let statements = Statements::default();
    let listening = tracing::subscriber::set_default(statements.clone());
    page.reload_only(only).await;
    drop(listening);
    let seen = statements.0.lock().unwrap_or_else(PoisonError::into_inner);
    seen.join("\n")
}

#[laravel::test(app = support::app)]
async fn a_visit_that_asks_for_a_part_reads_only_that_part(app: Application) {
    let admin = support::member(&app, "ada", true).await;
    let id = admin.user.id;
    let user = format!("/admin/users/{id}");
    let cases: [(&str, &[&str], &str, &str); 5] = [
        (
            "/admin/users",
            &["users", "hasMore"],
            "users",
            "invitations",
        ),
        (
            "/admin/users",
            &["invitations"],
            "invitations",
            "team_folders",
        ),
        (&user, &["detail"], "login_sessions", "team_folders"),
        (
            "/admin/permissions",
            &["rules"],
            "iam_rules",
            "plugin_resources",
        ),
        (
            "/account/agents",
            &["tokens"],
            "agent_tokens",
            "agent_calls",
        ),
    ];
    for (path, only, wanted, unwanted) in cases {
        let read = tables_read(&app, &admin, path, only).await;
        assert!(
            read.contains(wanted),
            "{path} {only:?} reads {wanted}:\n{read}"
        );
        assert!(
            !read.contains(unwanted),
            "{path} {only:?} reads {unwanted}:\n{read}"
        );
    }
}
