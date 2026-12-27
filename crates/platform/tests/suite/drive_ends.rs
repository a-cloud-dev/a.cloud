use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error};
use acloud_core::iam::{By, Condition, Effect, Principal, RuleFields};
use acloud_core::testing::history::versions;
use acloud_core::users::NewUser;
use acloud_files::Permissions;
use acloud_files::history::activity;
use acloud_search::{Among, Mode, Patience, Query};
use futures_util::TryStreamExt;

use crate::drive::{MAIN, file, folder, give, own_file, root, share};
use crate::harness::{Env, NOTES};

pub(crate) struct Opened {
    pub(crate) env: Env,
    pub(crate) node: i64,
}

impl Opened {
    pub(crate) async fn new() -> Self {
        let env = Env::new().await;
        let node = own_file(&env, env.ada, "a.pdf").await;
        give(&env, env.ada, node, true).await.unwrap();
        Self { env, node }
    }

    pub(crate) async fn version(&self) -> String {
        let found = self.env.cloud.files().find(self.env.ada, self.node).await;
        found.unwrap().node.etag
    }

    pub(crate) async fn text(&self) -> String {
        let found = self.env.cloud.files().find(self.env.ada, self.node).await;
        let node = found.unwrap().node;
        let content = node.content().unwrap();
        let stream = self
            .env
            .cloud
            .blobs
            .read(content, 0..u64::MAX)
            .await
            .unwrap();
        let parts: Vec<_> = stream.try_collect().await.unwrap();
        String::from_utf8(parts.concat()).unwrap()
    }

    pub(crate) async fn end(&self, person: i64, change: (&str, &str, &str)) -> String {
        end(&self.env, (person, self.node), change).await
    }
}

pub(crate) async fn end(
    env: &Env,
    (person, node): (i64, i64),
    (kept, text, version): (&str, &str, &str),
) -> String {
    let id = node.to_string();
    let upload: &[&str] = &["upload", "x", text];
    let save: &[&str] = &["file-end", &id, kept, version];
    env.run(NOTES, person, MAIN, &[upload, save])
        .await
        .remove(1)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_keeps_its_start_and_gets_a_new_end() {
    let file = Opened::new().await;
    let ada = file.env.ada;
    let first = file.version().await;

    let grown = file.end(ada, ("7", " and more", &first)).await;
    let second = file.version().await;
    let shorter = file.end(ada, ("4", "ract", &second)).await;

    assert!(grown.ends_with(&format!(":16:{second}:rw")), "{grown}");
    assert!(shorter.starts_with("ok:file:"), "{shorter}");
    assert_ne!(first, second);
    assert_eq!(file.text().await, "contract");
    let kept = versions(&file.env.cloud, ada, file.node).await.unwrap();
    let sizes: Vec<i64> = kept.iter().map(|version| version.size).collect();
    assert_eq!(sizes, [7]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_end_leaves_the_same_file_as_saving_it_whole() {
    let file = Opened::new().await;
    let env = &file.env;
    let whole = own_file(env, env.ada, "whole.pdf").await;
    give(env, env.ada, whole, true).await.unwrap();
    let id = whole.to_string();
    let before = env.cloud.files().find(env.ada, whole).await.unwrap();
    let upload: &[&str] = &["upload", "x", "content and more"];
    let save: &[&str] = &["file-autosave", &id, &before.node.etag];

    env.run(NOTES, env.ada, MAIN, &[upload, save]).await;
    file.end(env.ada, ("7", " and more", &file.version().await))
        .await;

    let saved = env.cloud.files().find(env.ada, whole).await.unwrap().node;
    let grown = env.cloud.files().find(env.ada, file.node).await;
    let grown = grown.unwrap().node;
    assert_eq!(
        (grown.content().unwrap(), grown.size),
        (saved.content().unwrap(), saved.size)
    );
    assert_eq!(grown.mime, saved.mime);
}

#[tokio::test(flavor = "multi_thread")]
async fn another_version_or_more_than_the_file_holds_is_refused() {
    let file = Opened::new().await;
    let ada = file.env.ada;
    let old = file.version().await;
    file.end(ada, ("7", "!", &old)).await;
    let now = file.version().await;

    let stale = file.end(ada, ("7", "?", &old)).await;
    let beyond = file.end(ada, ("9", "?", &now)).await;

    assert_eq!(stale, "err:conflict:the version changed");
    assert_eq!(beyond, "err:invalid:the file is shorter than what is kept");
    assert_eq!(file.text().await, "content!");
}

async fn deny_reading(env: &Env, person: i64) {
    let rule = RuleFields {
        name: "no reading".into(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".into()],
        principal: Some(Principal::User(person)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };
    let by = env.cloud.by(env.ada);
    env.cloud.iam.create_rule(&by, &rule).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_end_needs_the_right_to_read_and_to_change() {
    let file = Opened::new().await;
    let env = &file.env;
    let root = root(env, env.ada).await;
    let given = folder(env, env.ada, root, "given").await;
    let inside = crate::drive::file(env, env.ada, given, "b.pdf", "secret").await;
    share(env, given, Permissions::EDITOR).await;
    give(env, env.ada, given, true).await.unwrap();
    let version = || async {
        let found = env.cloud.files().find(env.ada, inside).await;
        found.unwrap().node.etag
    };
    let shared = end(env, (env.bob, inside), ("6", "!", &version().await)).await;
    assert!(shared.starts_with("ok:file:"), "{shared}");
    deny_reading(env, env.bob).await;
    let unread = end(env, (env.bob, inside), ("6", "?", &version().await)).await;
    assert_eq!(unread, "err:not-found:");

    let shown = own_file(env, env.ada, "shown.pdf").await;
    give(env, env.ada, shown, false).await.unwrap();
    let found = env.cloud.files().find(env.ada, shown).await.unwrap();
    let unchanged = end(env, (env.ada, shown), ("7", "!", &found.node.etag)).await;
    assert_eq!(unchanged, "err:denied:");
    let strange = file.end(env.bob, ("7", "!", &file.version().await)).await;
    assert_eq!(strange, "err:not-found:");
    assert_eq!(file.text().await, "content");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_whole_new_file_counts_against_the_quota() {
    let env = Env::new().await;
    let new = NewUser {
        username: "cy".into(),
        display_name: "Cy".into(),
        email: None,
        password: "cy-test-password-7".into(),
        is_admin: false,
        quota_bytes: Some(20),
    };
    let created = env.cloud.users.create(&By::System("test"), new).await;
    let cy = created.unwrap().id;
    let root = root(&env, cy).await;
    let node = file(&env, cy, root, "a.pdf", "ten bytes!").await;
    give(&env, cy, node, true).await.unwrap();
    let before = env.cloud.files().find(cy, node).await.unwrap().node.etag;

    let refused = end(&env, (cy, node), ("10", "one", &before)).await;

    assert!(refused.starts_with("err:limit:"), "{refused}");
    let after = env.cloud.files().find(cy, node).await.unwrap().node.etag;
    assert_eq!(before, after);
    let whole = blake3::hash(b"ten bytes!one").to_hex();
    let written = env.cloud.blobs.read(&whole, 0..1).await;
    assert!(matches!(written, Err(Error::NotFound)));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_trail_and_the_search_hear_of_a_new_end() {
    let env = Env::new().await;
    let root = root(&env, env.ada).await;
    let node = file(&env, env.ada, root, "notes.txt", "the pier").await;
    give(&env, env.ada, node, true).await.unwrap();
    let search = &env.cloud.search;
    search.index_now().await.unwrap();
    let before = env.cloud.files().find(env.ada, node).await.unwrap();

    let words = " and a zebrafinch";
    end(&env, (env.ada, node), ("8", words, &before.node.etag)).await;
    search.index_now().await.unwrap();

    let ctx = Ctx::person(env.ada, &env.cloud.iam);
    let mut c = env.cloud.base.connection().await.unwrap();
    let trail = activity(&mut c, &ctx, node).await.unwrap();
    let told: Vec<_> = trail
        .iter()
        .map(|entry| (entry.kind.as_str(), entry.actor_id))
        .collect();
    assert_eq!(
        told,
        [("updated", Some(env.ada)), ("created", Some(env.ada))]
    );
    let query = Query {
        text: "zebrafinch".into(),
        mode: Mode::Full,
        patience: Patience::Longer,
        kinds: Vec::new(),
        limit: 5,
        offset: 0,
        after: None,
        before: None,
        within: None,
        now: unix_now(),
    };
    let found = search.find(&ctx, &Among::EVERYTHING, &query).await.unwrap();
    let titles: Vec<&str> = found
        .groups
        .iter()
        .flat_map(|group| &group.hits)
        .map(|hit| hit.title.as_str())
        .collect();
    assert_eq!(titles, ["notes.txt"]);
}
