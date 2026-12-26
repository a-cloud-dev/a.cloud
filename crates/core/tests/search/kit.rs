use std::io::Write;

use acloud_base::secret::unix_now;
use acloud_core::search::{Answer, Hit, Mode, Patience, Request};

pub use crate::common::*;

pub fn request(user: i64, query: &str, mode: Mode) -> Request {
    Request {
        user,
        query: query.to_owned(),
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

pub async fn find(w: &World, user: i64, query: &str) -> Answer {
    w.cloud
        .search
        .search(&request(user, query, Mode::Full))
        .await
        .expect("search")
}

pub async fn instant(w: &World, user: i64, query: &str) -> Answer {
    w.cloud
        .search
        .search(&request(user, query, Mode::Instant))
        .await
        .expect("search")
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
    let is_ready = w.cloud.search.vectors_ready().await.expect("an answer");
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
