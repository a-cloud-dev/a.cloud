use acloud_core::testing::plugin_store as store;
use acloud_runtime::{Error, FaultKind};

use crate::harness::{Env, NOTES, user};

const DENIED: &str = "err:denied:";

struct Shared {
    env: Env,
    bob: String,
    carol_id: i64,
    carol: String,
}

impl Shared {
    async fn new(bob_holds: &str) -> Self {
        let env = Env::new().await;
        let carol_id = user(&env.cloud, "carol", "Carol", false).await;
        let (bob, carol) = (env.bob.to_string(), carol_id.to_string());
        let lines = env
            .notes(&[
                &["register", "page", "p"],
                &["grant", "page", "p", &bob, bob_holds],
            ])
            .await;
        assert!(lines.iter().all(|l| l.starts_with("ok:")), "{lines:?}");
        Self {
            env,
            bob,
            carol_id,
            carol,
        }
    }

    async fn group(&self, members: &[i64]) -> String {
        let group = acloud_core::testing::groups::create(&self.env.cloud, "editors")
            .await
            .unwrap();
        acloud_core::testing::groups::set_members(&self.env.cloud, group.id, members)
            .await
            .unwrap();
        format!("group:{}", group.id)
    }

    async fn fill(&self, count: i32) {
        store::fill_shares(&self.env.cloud.db, NOTES, ("page", "p"), count)
            .await
            .unwrap();
    }

    async fn owner_grants(&self, to: &str, actions: &str) -> String {
        let step: &[&str] = &["grant", "page", "p", to, actions];
        let line = self.env.notes(&[step]).await.remove(0);
        line.strip_prefix("ok:").expect(&line).to_owned()
    }

    async fn as_bob(&self, steps: &[&[&str]]) -> Vec<String> {
        self.env.run(NOTES, self.env.bob, "main", steps).await
    }

    async fn holds(&self, user: i64, action: &str) -> bool {
        let step: &[&str] = &["check", NOTES, "page", "p", action];
        let line = self.env.run(NOTES, user, "main", &[step]).await.remove(0);
        line == "ok:true"
    }

    fn denials(&self) -> usize {
        let hops = self.env.audit.hops.lock().unwrap();
        hops.iter()
            .filter(|hop| hop.outcome == Err(Error::Refused(FaultKind::Denied)))
            .count()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_delegate_cannot_raise_their_own_actions() {
    let shared = Shared::new("share,read").await;

    let lines = shared
        .as_bob(&[&["grant", "page", "p", &shared.bob, "share,read,write"]])
        .await;

    assert_eq!(lines, [DENIED]);
    assert!(!shared.holds(shared.env.bob, "write").await);
    assert_eq!(shared.denials(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_delegate_cannot_raise_their_actions_through_a_group() {
    let shared = Shared::new("read").await;
    let group = shared.group(&[shared.env.bob]).await;
    shared.owner_grants(&group, "share,read").await;

    let lines = shared
        .as_bob(&[
            &["grant", "page", "p", &group, "share,read,write"],
            &["grant", "page", "p", &shared.bob, "read,write"],
        ])
        .await;

    assert_eq!(lines, [DENIED; 2]);
    assert!(!shared.holds(shared.env.bob, "write").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_delegate_cannot_grant_what_they_do_not_hold() {
    let shared = Shared::new("share,read").await;

    let lines = shared
        .as_bob(&[&["grant", "page", "p", &shared.carol, "read,write"]])
        .await;

    assert_eq!(lines, [DENIED]);
    assert!(!shared.holds(shared.carol_id, "read").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_delegate_cannot_weaken_or_remove_a_stronger_share() {
    let shared = Shared::new("share,read").await;
    let stronger = shared.owner_grants(&shared.carol, "read,write").await;

    let lines = shared
        .as_bob(&[
            &["grant", "page", "p", &shared.carol, "read"],
            &["revoke", &stronger],
        ])
        .await;

    assert_eq!(lines, [DENIED; 2]);
    assert!(shared.holds(shared.carol_id, "write").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_delegate_passes_on_what_they_hold_directly_and_through_a_group() {
    let shared = Shared::new("share,read").await;
    let group = shared.group(&[shared.env.bob]).await;
    shared.owner_grants(&group, "read,write").await;

    let granted = shared
        .as_bob(&[&["grant", "page", "p", &shared.carol, "read,write"]])
        .await;

    let share = granted[0].strip_prefix("ok:").expect(&granted[0]);
    assert!(shared.holds(shared.carol_id, "write").await);
    let changed = shared
        .as_bob(&[
            &["grant", "page", "p", &shared.carol, "read"],
            &["revoke", share],
        ])
        .await;
    assert!(changed.iter().all(|l| l.starts_with("ok:")), "{changed:?}");
    assert!(!shared.holds(shared.carol_id, "read").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_owner_grants_every_action() {
    let shared = Shared::new("read").await;

    shared
        .owner_grants(&shared.carol, "share,read,write,delete")
        .await;

    assert!(shared.holds(shared.carol_id, "delete").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn anyone_may_reduce_and_leave_their_own_share() {
    let shared = Shared::new("read,write").await;
    let own = shared.owner_grants(&shared.bob, "read,write").await;

    let lines = shared
        .as_bob(&[
            &["grant", "page", "p", &shared.bob, "read,delete"],
            &["grant", "page", "p", &shared.bob, "read"],
            &["grant", "page", "p", &shared.bob, "read,write"],
        ])
        .await;

    assert_eq!(
        lines,
        [DENIED.to_owned(), format!("ok:{own}"), DENIED.into()]
    );
    assert!(!shared.holds(shared.env.bob, "write").await);
    let left = shared.as_bob(&[&["revoke", &own]]).await;
    assert_eq!(left, ["ok:"]);
    assert!(!shared.holds(shared.env.bob, "read").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_share_can_still_change_when_the_resource_is_full() {
    let shared = Shared::new("read,write").await;
    shared.fill(199).await;

    let reduced = shared
        .as_bob(&[&["grant", "page", "p", &shared.bob, "read"]])
        .await;
    assert!(reduced[0].starts_with("ok:"), "{reduced:?}");
    assert!(!shared.holds(shared.env.bob, "write").await);
    shared.owner_grants(&shared.bob, "read,write").await;
    assert!(shared.holds(shared.env.bob, "write").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_resource_takes_no_more_than_two_hundred_shares() {
    let shared = Shared::new("read").await;
    shared.fill(198).await;
    shared.owner_grants(&shared.carol, "read").await;
    let group = shared.group(&[]).await;

    let lines = shared
        .env
        .notes(&[&["grant", "page", "p", &group, "read"]])
        .await;

    assert!(lines[0].starts_with("err:limit:"), "{lines:?}");
}
