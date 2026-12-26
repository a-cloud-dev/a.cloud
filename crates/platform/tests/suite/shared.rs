use acloud_core::iam::{Condition, Effect, Kind, Principal, Resource, RuleFields};
use acloud_core::testing::plugin_store as store;

use crate::harness::{Env, NOTES, user};

const DENIED: &str = "err:denied:";

struct Team {
    env: Env,
    ada: String,
    bob: String,
}

impl Team {
    async fn new() -> Self {
        let env = Env::new().await;
        let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
        Self { env, ada, bob }
    }

    async fn run(&self, user: i64, steps: &[&[&str]]) -> Vec<String> {
        self.env.run(NOTES, user, "main", steps).await
    }

    async fn holds(&self, user: i64, id: &str, action: &str) -> bool {
        let step: &[&str] = &["check", NOTES, "page", id, action];
        self.run(user, &[step]).await == ["ok:true"]
    }

    async fn managed_by_both(&self, id: &str) -> (String, String) {
        let ada = format!("{}=share,read", self.ada);
        let bob = format!("{}=share,read", self.bob);
        let lines = self
            .env
            .notes(&[&["shared", "page", id, &ada, &bob], &["grants", "page", id]])
            .await;
        assert_eq!(lines[0], "ok:", "{lines:?}");
        (
            share_of(&lines[1], &self.ada),
            share_of(&lines[1], &self.bob),
        )
    }

    async fn deny(&self, actions: &[&str], principal: i64, scope: Option<Resource>) {
        let fields = RuleFields {
            name: "keep out".into(),
            description: String::new(),
            effect: Effect::Deny,
            actions: actions
                .iter()
                .map(|action| format!("plugin:{NOTES}:page:{action}"))
                .collect(),
            principal: Some(Principal::User(principal)),
            scope,
            condition: Condition::Always,
            enabled: true,
        };
        self.env
            .cloud
            .iam
            .create_rule(&self.env.cloud.by(self.env.ada), &fields)
            .await
            .unwrap();
    }

    async fn resource(&self, id: &str) -> Resource {
        let number = store::resource_number(&self.env.cloud.db, "main", NOTES, id)
            .await
            .unwrap();
        Resource {
            kind: Kind::Plugin,
            id: number,
        }
    }
}

fn share_of(listed: &str, user: &str) -> String {
    listed
        .trim_start_matches("ok:")
        .split(';')
        .find(|entry| entry.contains(&format!("|user {user}|")))
        .and_then(|entry| entry.split('|').next())
        .expect(listed)
        .to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn who_a_rule_keeps_from_sharing_is_no_manager_left() {
    let team = Team::new().await;
    let (ada_share, _) = team.managed_by_both("s1").await;
    team.deny(&["share"], team.env.bob, None).await;

    let lines = team.run(team.env.ada, &[&["revoke", &ada_share]]).await;

    assert!(lines[0].starts_with("err:conflict:"), "{lines:?}");
    assert!(team.holds(team.env.ada, "s1", "share").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_creator_loses_access_at_the_next_call() {
    let team = Team::new().await;
    let (ada_share, _) = team.managed_by_both("s1").await;
    assert!(team.holds(team.env.ada, "s1", "read").await);

    let removed = team.run(team.env.bob, &[&["revoke", &ada_share]]).await;

    assert_eq!(removed, ["ok:"]);
    assert!(!team.holds(team.env.ada, "s1", "read").await);
    let after = team
        .env
        .notes(&[
            &["grant", "page", "s1", &team.ada, "read"],
            &["grants", "page", "s1"],
            &["transfer", "page", "s1", &team.ada],
            &["unregister", "page", "s1"],
        ])
        .await;
    assert_eq!(after, [DENIED; 4]);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_managers_who_remove_each_other_leave_one() {
    let team = Team::new().await;
    for round in 0..12 {
        let id = format!("race{round}");
        let (ada_share, bob_share) = team.managed_by_both(&id).await;
        let by_ada: &[&[&str]] = &[&["revoke", &bob_share]];
        let by_bob: &[&[&str]] = &[&["revoke", &ada_share]];

        let (first, second) = tokio::join!(
            team.run(team.env.ada, by_ada),
            team.run(team.env.bob, by_bob)
        );

        let succeeded = [&first[0], &second[0]]
            .iter()
            .filter(|line| line.as_str() == "ok:")
            .count();
        assert_eq!(succeeded, 1, "{first:?} {second:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_managers_who_leave_at_once_leave_one() {
    let team = Team::new().await;
    for round in 0..12 {
        let id = format!("leave{round}");
        let (ada_share, bob_share) = team.managed_by_both(&id).await;
        let by_ada: &[&[&str]] = &[&["revoke", &ada_share]];
        let by_bob: &[&[&str]] = &[&["revoke", &bob_share]];

        let (first, second) = tokio::join!(
            team.run(team.env.ada, by_ada),
            team.run(team.env.bob, by_bob)
        );

        let refused = [&first[0], &second[0]]
            .iter()
            .filter(|line| line.starts_with("err:conflict:"))
            .count();
        assert_eq!(refused, 1, "{first:?} {second:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_resource_keeps_someone_who_may_share_it() {
    let team = Team::new().await;
    let nobody = format!("{}=read", team.ada);
    let manager = format!("{}=share,read", team.ada);
    let empty = acloud_core::testing::groups::create(&team.env.cloud, "empty")
        .await
        .unwrap();
    let empty = format!("group:{}", empty.id);
    let lines = team
        .env
        .notes(&[
            &["shared", "page", "k1", &nobody],
            &["shared", "page", "k1", &manager],
            &["grant", "page", "k1", &empty, "share,read"],
            &["grant", "page", "k1", &team.ada, "read"],
            &["grants", "page", "k1"],
        ])
        .await;
    assert!(lines[0].starts_with("err:conflict:"), "{lines:?}");
    assert_eq!(lines[1], "ok:");
    assert!(lines[3].starts_with("err:conflict:"), "{lines:?}");
    let own = share_of(&lines[4], &team.ada);

    let left = team.env.notes(&[&["revoke", &own]]).await;
    let owner_only = team
        .env
        .notes(&[&["transfer", "page", "k1", &team.bob]])
        .await;

    assert!(left[0].starts_with("err:conflict:"), "{left:?}");
    assert_eq!(owner_only, [DENIED]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deny_rule_hides_a_resource_from_every_way_in() {
    let team = Team::new().await;
    team.managed_by_both("d1").await;
    team.managed_by_both("d2").await;
    let first = team.resource("d1").await;

    team.deny(&["read", "share"], team.env.bob, Some(first))
        .await;

    assert!(!team.holds(team.env.bob, "d1", "read").await);
    assert!(team.holds(team.env.bob, "d2", "read").await);
    assert!(team.holds(team.env.ada, "d1", "read").await);
    let refused = team
        .run(
            team.env.bob,
            &[
                &["grants", "page", "d1"],
                &["grant", "page", "d1", &team.ada, "read"],
                &["unregister", "page", "d1"],
            ],
        )
        .await;
    assert_eq!(refused, [DENIED; 3]);
    team.deny(&["read"], team.env.bob, None).await;
    assert!(!team.holds(team.env.bob, "d2", "read").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deny_rule_wins_over_ownership() {
    let team = Team::new().await;
    team.env.notes(&[&["register", "page", "mine"]]).await;

    team.deny(&["read", "share"], team.env.ada, None).await;

    assert!(!team.holds(team.env.ada, "mine", "read").await);
    assert!(!team.holds(team.env.ada, "mine", "write").await);
    let refused = team
        .env
        .notes(&[
            &["grant", "page", "mine", &team.bob, "read,write"],
            &["transfer", "page", "mine", &team.bob],
            &["unregister", "page", "mine"],
        ])
        .await;
    assert_eq!(refused, [DENIED; 3]);
}

#[tokio::test(flavor = "multi_thread")]
async fn explorer_and_simulator_know_plugin_resources() {
    let team = Team::new().await;
    team.managed_by_both("e1").await;
    let resource = team.resource("e1").await;
    let iam = &team.env.cloud.iam;
    let read = format!("plugin:{NOTES}:page:read");
    let kinds = team.env.cloud.app_rights.plugin_kinds().await.unwrap();
    assert!(
        kinds
            .iter()
            .any(|k| k.plugin == NOTES && k.kind == "page" && k.actions.len() == 4)
    );
    team.deny(&["read"], team.env.bob, Some(resource)).await;

    let explained = iam
        .explain(
            &team.env.cloud.by(team.env.ada),
            team.env.bob,
            &read,
            resource,
        )
        .await
        .unwrap();
    let who = iam
        .who_can(&team.env.cloud.by(team.env.ada), &read, resource)
        .await
        .unwrap();
    let what = iam
        .what_can(&team.env.cloud.by(team.env.ada), team.env.bob)
        .await
        .unwrap();
    let choices = iam.choices(&team.env.cloud.by(team.env.ada)).await.unwrap();

    assert!(!explained.decision.allowed);
    assert!(explained.decision.denying_rule().is_some());
    assert_eq!(who.len(), 1);
    assert_eq!(who[0].person.id, team.env.ada);
    let holding = what
        .holdings
        .iter()
        .find(|holding| holding.resource == resource)
        .unwrap();
    assert!(holding.allowed.is_empty(), "{:?}", holding.allowed);
    assert_eq!(holding.denied.len(), 2);
    assert!(
        choices
            .resources
            .iter()
            .any(|(found, _)| *found == resource)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_site_administrator_without_a_grant_sees_nothing() {
    let team = Team::new().await;
    let manager = format!("{}=share,read", team.bob);
    let made = team
        .run(team.env.bob, &[&["shared", "page", "private", &manager]])
        .await;
    assert_eq!(made, ["ok:"]);

    let admin = team
        .env
        .notes(&[
            &["check", NOTES, "page", "private", "read"],
            &["grants", "page", "private"],
            &["grant", "page", "private", &team.ada, "read"],
            &["unregister", "page", "private"],
        ])
        .await;

    assert_eq!(admin, ["ok:false", DENIED, DENIED, DENIED]);
    let resource = team.resource("private").await;
    let explained = team
        .env
        .cloud
        .iam
        .explain(
            &team.env.cloud.by(team.env.ada),
            team.env.ada,
            &format!("plugin:{NOTES}:page:read"),
            resource,
        )
        .await
        .unwrap();
    assert!(!explained.decision.allowed && explained.decision.hidden);
}

#[tokio::test(flavor = "multi_thread")]
async fn equal_ids_in_two_tenants_never_meet() {
    let team = Team::new().await;
    let carol = user(&team.env.cloud, "carol", "Carol", false).await;
    let carol_member = format!("{carol}=share,read");
    team.managed_by_both("same").await;
    let other = team
        .env
        .run(
            NOTES,
            carol,
            "beta",
            &[
                &["check", NOTES, "page", "same", "read"],
                &["shared", "page", "same", &carol_member],
                &["grants", "page", "same"],
            ],
        )
        .await;

    assert_eq!(other[..2], ["ok:false", "ok:"]);
    assert!(!other[2].contains(&format!("|user {}|", team.bob)));
    assert!(!team.holds(carol, "same", "read").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_declared_kinds_and_actions_are_accepted() {
    let team = Team::new().await;
    let lines = team
        .env
        .notes(&[
            &["register", "secret", "x"],
            &["register", "page", "declared"],
            &["grant", "page", "declared", &team.bob, "admin"],
        ])
        .await;

    assert!(lines[0].starts_with("err:invalid:"), "{lines:?}");
    assert!(lines[2].starts_with("err:invalid:"), "{lines:?}");
}
