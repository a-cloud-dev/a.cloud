use acloud_base::Ctx;
use acloud_base::Error;
use acloud_core::iam::{AppRights, By, Client, Principal};
use acloud_rights::zones::NetworkZone;
use sqlx::PgPool;

use crate::kit::*;

fn client() -> Client {
    Client {
        address: "192.0.2.7".to_owned(),
        agent: "test".to_owned(),
    }
}

fn vpn() -> NetworkZone {
    NetworkZone {
        id: "vpn".to_owned(),
        label: "VPN".to_owned(),
        rank: 10,
        cidrs: vec!["10.0.0.0/8".to_owned()],
        proxy_header_value: String::new(),
    }
}

fn refused<T>(found: Result<T, Error>) {
    assert!(matches!(found, Err(Error::Forbidden)));
}

async fn may_not_administer(w: &World, by: &By<'_>, kept: i64, rights: &AppRights) {
    let fields = crate::deny("no deleting", &["files.node.delete"]);
    refused(w.cloud.iam.create_rule(by, &fields).await);
    refused(w.cloud.iam.update_rule(by, kept, &fields).await);
    refused(w.cloud.iam.delete_rule(by, kept).await);
    refused(w.cloud.iam.list_rules(by).await);
    refused(rights.name_plugin_manager(by, 1, Principal::User(1)).await);
    refused(rights.delete_left(by, 1).await);
    refused(rights.take_back(by, 1).await);
    refused(rights.unmanaged(by).await);
    refused(w.cloud.access.save_zones(by, &[vpn()]).await);
    refused(w.cloud.access.save_policies(by, &[]).await);
    refused(w.cloud.access.save_refused(by, &[]).await);
}

#[sqlx::test]
async fn the_agent_of_an_administrator_changes_no_rule_role_or_zone(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let own = w.cloud.by(root);
    let kept = crate::rule(&w.cloud, root, &crate::deny("kept", &["files.node.delete"])).await;
    let token = crate::agents::token(
        &w,
        root,
        acloud_core::agents::READ | acloud_core::agents::WRITE,
    )
    .await;

    for token in [None, Some(token)] {
        let by = By::Person(Ctx::agent(root, token, &w.cloud.iam), client());
        may_not_administer(&w, &by, kept.id, &w.cloud.app_rights).await;
    }

    let rules = w.cloud.iam.list_rules(&own).await.expect("rules");
    assert!(
        rules
            .iter()
            .any(|rule| rule.id == kept.id && rule.name == "kept")
    );
    w.cloud
        .access
        .save_zones(&own, &[vpn()])
        .await
        .expect("zones");
}

#[sqlx::test]
async fn somebody_signing_in_changes_nothing(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let kept = crate::rule(&w.cloud, root, &crate::deny("kept", &["files.node.delete"])).await;

    may_not_administer(&w, &By::SigningIn(client()), kept.id, &w.cloud.app_rights).await;
}

#[sqlx::test]
async fn who_was_an_administrator_saves_no_zone_any_more(db: PgPool) {
    let w = world(db);
    let changes = [
        ("demoted", "UPDATE users SET is_admin = FALSE WHERE id = $1"),
        (
            "disabled",
            "UPDATE users SET is_disabled = TRUE WHERE id = $1",
        ),
    ];
    for (name, change) in changes {
        let person = site_admin(&w, name).await;
        let by = w.cloud.by(person);
        let access = &w.cloud.access;
        access.save_zones(&by, &[vpn()]).await.expect("zones");
        sqlx::query(change)
            .bind(person)
            .execute(&w.db)
            .await
            .expect("change");

        let renamed = NetworkZone {
            label: format!("by {name}"),
            ..vpn()
        };
        refused(access.save_zones(&by, &[renamed]).await);
        refused(access.save_policies(&by, &[]).await);
        refused(access.save_refused(&by, &[]).await);
    }

    let label: String = sqlx::query_scalar("SELECT label FROM network_zones WHERE id = 'vpn'")
        .fetch_one(&w.db)
        .await
        .expect("zone");
    assert_eq!(label, "VPN");
}
