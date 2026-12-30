use acloud_core::testing::plugin_secrets;
use acloud_core::testing::plugin_store as store;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};
use acloud_store::SecretVault;

use crate::capture::Captured;
use crate::harness::{Env, NOTES, OTHER, SCOPE, TestVault};

const HOST: &str = "api.example.test";
const VALUE: &str = "hunter2-very-secret";

fn set(name: &'static str) -> [&'static str; 4] {
    ["secret-set", name, VALUE, HOST]
}

async fn invocation(env: &Env, plugin: &str) -> Invocation {
    Invocation {
        scope: SCOPE.into(),
        generation: env.generation,
        tenant: "main".into(),
        plugin: plugin.into(),
        digest: blake3::hash(crate::guest::guest()).to_hex().to_string(),
        principal: Principal::User(env.ada),
        agent_key: None,
        is_unattended: false,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_is_set_seen_and_removed_but_belongs_to_one_plugin_and_tenant() {
    let env = Env::new().await;

    let lines = env
        .notes(&[
            &["secret-is-set", "key"],
            &set("key"),
            &["secret-is-set", "key"],
        ])
        .await;

    assert_eq!(lines, ["ok:false", "ok:", "ok:true"]);
    let asked: &[&str] = &["secret-is-set", "key"];
    assert_eq!(
        env.run(OTHER, env.ada, "main", &[asked]).await,
        ["ok:false"]
    );
    assert_eq!(
        env.run(NOTES, env.ada, "acme", &[asked]).await,
        ["ok:false"]
    );
    env.run(OTHER, env.ada, "main", &[&["secret-remove", "key"]])
        .await;
    let gone = env.notes(&[asked, &["secret-remove", "key"], asked]).await;
    assert_eq!(gone, ["ok:true", "ok:", "ok:false"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_value_is_stored_sealed_and_is_given_only_for_its_host() {
    let env = Env::new().await;
    env.notes(&[&set("key")]).await;

    let stored = plugin_secrets::secret_rows(&env.cloud.db).await.unwrap();

    assert_eq!(stored, [(TestVault.seal(VALUE).unwrap(), HOST.to_owned())]);
    let notes = invocation(&env, NOTES).await;
    let given = env.capabilities.secrets.open(&notes, "key", HOST).await;
    assert_eq!(given.unwrap().reveal(), VALUE);
    for (plugin, host) in [(NOTES, "other.example.test"), (OTHER, HOST)] {
        let asked = invocation(&env, plugin).await;
        let refused = env.capabilities.secrets.open(&asked, "key", host).await;
        assert_eq!(refused.unwrap_err(), CapabilityError::Denied);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn hosts_the_plugin_does_not_declare_and_bad_input_are_refused() {
    let env = Env::new().await;

    let lines = env
        .notes(&[
            &["secret-set", "key", VALUE, "evil.example.test"],
            &["secret-set", "Key With Space", VALUE, HOST],
            &["secret-set", "key", "a\nb", HOST],
            &["secret-set", "key", "", HOST],
            &["secret-is-set", "key"],
        ])
        .await;

    assert!(
        lines[..4]
            .iter()
            .all(|line| line.starts_with("err:invalid:")),
        "{lines:?}"
    );
    assert!(lines.iter().all(|line| !line.contains(VALUE)), "{lines:?}");
    assert_eq!(lines[4], "ok:false");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_follows_the_transaction_of_the_plugin() {
    let env = Env::new().await;

    let lines = env
        .notes(&[
            &["begin"],
            &set("key"),
            &["secret-is-set", "key"],
            &["rollback"],
            &["secret-is-set", "key"],
            &["begin"],
            &set("key"),
            &["commit"],
            &["secret-is-set", "key"],
        ])
        .await;

    assert_eq!(lines[2], "ok:true");
    assert_eq!(lines[4], "ok:false");
    assert_eq!(lines[8], "ok:true");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_appears_in_no_audit_row_log_line_or_error_text() {
    const MARKED: &str = "marked-secret-7f3a9c";
    let logs = Captured::start();
    let env = Env::new().await;
    let set: &[&str] = &["secret-set", "key", MARKED, HOST];

    let mut said = env
        .notes(&[
            set,
            &["secret-set", "key", MARKED, "evil.example.test"],
            &["secret-set", "Bad Name", MARKED, HOST],
            &["begin"],
            set,
            &["commit"],
        ])
        .await;
    store::hide_secrets(&env.cloud.owner).await.unwrap();
    said.extend(env.notes(&[set, &["secret-is-set", "key"]]).await);

    assert!(
        said.iter().any(|line| line == "err:unavailable:"),
        "{said:?}"
    );
    assert!(said.iter().all(|line| !line.contains(MARKED)), "{said:?}");
    let audit = store::audit_text(&env.cloud.db).await.unwrap();
    assert!(audit.contains("component."), "{audit}");
    assert!(!audit.contains(MARKED));
    let logged = logs.text();
    assert!(logged.contains("a platform capability failed"), "{logged}");
    assert!(!logged.contains(MARKED));
}

#[test]
fn the_log_tells_whether_the_database_or_the_core_failed_a_capability() {
    let logs = Captured::start();
    let database = sqlx::Error::Protocol("marked-by-the-database".into());

    assert_eq!(
        CapabilityError::from(database),
        CapabilityError::Unavailable
    );
    let core = CapabilityError::from(acloud_base::Error::WorkerStopped);
    assert_eq!(core, CapabilityError::Unavailable);

    let logged = logs.text();
    let told = |words: &str, cause: &str| {
        logged
            .lines()
            .any(|line| line.contains(words) && line.contains(cause))
    };
    let from_database = "a platform capability failed in the database";
    assert!(told(from_database, "marked-by-the-database"), "{logged}");
    let from_core = "a platform capability failed in the core";
    assert!(told(from_core, "a background worker stopped"), "{logged}");
}
