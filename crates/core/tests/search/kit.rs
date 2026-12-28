use std::io::Write;

use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error};
use acloud_search::{
    Among, Answer, EmbeddingChange, EmbeddingSettings, Hit, Mode, Patience, Query,
};

pub use crate::common::*;

pub fn asked(query: &str, mode: Mode) -> Query {
    Query {
        text: query.to_owned(),
        mode,
        patience: Patience::Longer,
        kinds: Vec::new(),
        limit: 50,
        offset: 0,
        after: None,
        before: None,
        within: None,
        now: unix_now(),
    }
}

pub async fn answered(w: &World, user: i64, query: &Query) -> Answer {
    let ctx = Ctx::person(user, &w.cloud.iam);
    let found = w.cloud.search.find(&ctx, &Among::EVERYTHING, query).await;
    found.expect("an answer")
}

pub async fn admin(w: &World, name: &str) -> i64 {
    let id = user(w, name).await;
    let raised = sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await;
    raised.expect("an administrator");
    id
}

pub async fn configure(
    w: &World,
    who: i64,
    change: &EmbeddingChange,
) -> Result<EmbeddingSettings, Error> {
    let mut tx = w.cloud.base.begin();
    let ctx = Ctx::person(who, &w.cloud.iam);
    let settings = acloud_search::configure(&mut tx, &ctx, ("", ""), change).await?;
    tx.commit().await?;
    Ok(settings)
}

pub async fn find(w: &World, user: i64, query: &str) -> Answer {
    answered(w, user, &asked(query, Mode::Full)).await
}

pub async fn instant(w: &World, user: i64, query: &str) -> Answer {
    answered(w, user, &asked(query, Mode::Instant)).await
}

pub fn hits(answer: &Answer) -> Vec<&Hit> {
    answer.groups.iter().flat_map(|group| &group.hits).collect()
}

pub fn titles(answer: &Answer) -> Vec<String> {
    hits(answer)
        .iter()
        .map(|hit| {
            hit.title
                .strip_suffix(".md")
                .unwrap_or(&hit.title)
                .to_owned()
        })
        .collect()
}

pub async fn has_vectors(w: &World) -> bool {
    let is_ready = w.cloud.search.has_vectors().await.expect("an answer");
    if !is_ready {
        assert!(
            std::env::var_os("CI").is_none(),
            "this PostgreSQL has no pgvector 0.8, and in CI that proof must run: docs/ci.md"
        );
        let test = std::thread::current();
        let name = test.name().unwrap_or("a test");
        let told = writeln!(
            std::io::stderr(),
            "\nNOT RUN: {name}: this PostgreSQL has no vector extension"
        );
        told.expect("a place to say so");
    }
    is_ready
}

pub async fn index(w: &World) {
    let report = w.cloud.search.index_now().await.expect("work");
    assert_eq!(report.failed, 0);
}

pub async fn page(w: &World, owner: i64, title: &str, text: &str) -> i64 {
    let root = root_id(w, owner).await;
    let written = file(w, owner, root, &format!("{title}.md"), text).await;
    written.node.id
}
