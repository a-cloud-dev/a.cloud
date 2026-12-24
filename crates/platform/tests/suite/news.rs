use std::time::Duration;

use acloud_core::plugins::ComponentGrant;
use acloud_runtime::Identity;

use crate::everyone::set_disabled;
use crate::harness::{Env, NOTES, OTHER, SCOPE};
use crate::notifications::bell;
use crate::search::{found, index};

impl Env {
    async fn told(&self, about: &str, people: &[i64]) -> String {
        let people: Vec<String> = people.iter().map(ToString::to_string).collect();
        let mut step = vec!["notify", "shared", about, ""];
        step.extend(people.iter().map(String::as_str));
        let mut call = self.invocation(NOTES, self.ada, "main", &[&step]);
        call.caller.identity = Identity::Service(NOTES.into());
        let lines = self.call(call, Duration::from_secs(20)).await.unwrap();
        lines.into_iter().next().unwrap()
    }

    pub async fn give_bob(&self, collection: &str, role: &str) -> String {
        let bob = self.bob.to_string();
        self.done(self.ada, &["grant", collection, &bob, role])
            .await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn news_about_an_address_book_reaches_whoever_can_read_it_now() {
    let env = Env::new().await;
    let both = [env.ada, env.bob];
    let book = env.own_book(env.ada).await;
    let about = format!("address-book/{book}");
    assert_eq!(env.told(&about, &both).await, "ok:1");

    let share = env.give_bob(&book, "view").await;
    assert_eq!(env.told(&about, &both).await, "ok:2");

    env.done(env.ada, &["revoke", &book, &share]).await;
    assert_eq!(env.told(&about, &both).await, "ok:1");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disabled_person_is_told_nothing_about_an_address_book() {
    let env = Env::new().await;
    let book = env.own_book(env.ada).await;
    env.give_bob(&book, "edit").await;
    set_disabled(&env, true).await;

    let told = env
        .told(&format!("address-book/{book}"), &[env.ada, env.bob])
        .await;

    assert_eq!(told, "ok:1");
    assert!(bell(&env, env.bob).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_permission_for_address_books_nobody_is_told_about_them() {
    let env = Env::new().await;
    let book = env.own_book(env.ada).await;
    let grant = ComponentGrant {
        scope: SCOPE,
        plugin: NOTES,
        capability: "acloud:platform/collections",
        resource: None,
    };
    env.cloud
        .plugins
        .revoke_component_capability(&grant, None)
        .await
        .unwrap();

    let told = env.told(&format!("address-book/{book}"), &[env.ada]).await;

    assert_eq!(told, "ok:0");
    assert!(bell(&env, env.ada).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn news_about_an_undeclared_kind_is_an_error_and_not_silence() {
    let env = Env::new().await;

    let told = env.told("wish/1", &[env.ada]).await;
    let indexed = env
        .as_user(env.ada, &["index", "e1", "wish/1", "A wish"])
        .await;

    for answer in [told, indexed] {
        assert!(
            answer.contains("nobody can see `wish`: declare the resource"),
            "{answer}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_entry_about_an_address_book_is_found_by_whoever_can_read_it_and_nobody_else() {
    let env = Env::new().await;
    let book = env.own_book(env.ada).await;
    let about = format!("address-book/{book}");
    env.notes(&[&["index", "book", &about, "Zeppelin"]]).await;
    index(&env).await;
    let hits = async |user: i64| {
        let mine = env.done(user, &["seek", "Zeppelin", "10"]).await;
        let everywhere = found(&env, user, "Zeppelin").await;
        assert_eq!(mine.is_empty(), everywhere.is_empty(), "{mine}");
        !mine.is_empty()
    };
    assert!(hits(env.ada).await);
    assert!(!hits(env.bob).await);

    let share = env.give_bob(&book, "view").await;
    assert!(hits(env.bob).await);

    env.done(env.ada, &["revoke", &book, &share]).await;
    assert!(!hits(env.bob).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_that_declares_address_books_itself_keeps_its_own_rules() {
    let env = Env::new().await;
    let book = env.own_book(env.ada).await;
    let about = format!("address-book/{book}");
    let ada = env.ada.to_string();
    let tell: &[&str] = &["notify", "shared", &about, "", &ada];

    let lines = env
        .run(
            OTHER,
            env.ada,
            "main",
            &[tell, &["register", "address-book", &book], tell],
        )
        .await;

    assert_eq!(lines, ["ok:0", "ok:", "ok:1"]);
}
