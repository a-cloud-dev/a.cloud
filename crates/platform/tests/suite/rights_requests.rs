use acloud_core::iam::By;
use acloud_core::testing::committed;
use std::time::Duration;

use acloud_apps::ComponentGrant;

use crate::harness::{Env, NOTES, SCOPE};
use crate::servers::{approve, entry, inside};
use crate::switching::turn;
use crate::web::{OWN, Web};

#[derive(Debug, Clone, Copy)]
enum Withdrawn {
    Grant,
    App,
}

async fn withdraw(env: &Env, what: Withdrawn) {
    match what {
        Withdrawn::Grant => {
            let grant = ComponentGrant {
                plugin: NOTES,
                capability: "acloud:platform/authorization",
                resource: None,
            };
            committed(&env.cloud, async |tx| {
                acloud_apps::permit(
                    tx,
                    SCOPE,
                    acloud_apps::Change::Revoke(grant),
                    &By::System("test"),
                )
                .await
            })
            .await
            .unwrap();
        }
        Withdrawn::App => turn(&env.cloud, NOTES, false).await.unwrap(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_right_taken_away_in_the_middle_of_a_request_counts_for_its_next_step() {
    for what in [Withdrawn::Grant, Withdrawn::App] {
        let web = Web::start().await;
        let env = Env::with_outbound(inside(&web)).await;
        approve(&env, &entry(&web, OWN, true)).await;
        env.notes(&[&["register", "page", "p"]]).await;
        let url = web.url(OWN, "/slow");
        let call = env.invocation(
            NOTES,
            env.ada,
            "main",
            &[
                &["http", "get", &url, "", "0"],
                &["check", NOTES, "page", "p", "read"],
            ],
        );

        let (answered, ()) = tokio::join!(env.call(call, Duration::from_secs(20)), async {
            while web.seen().is_empty() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            withdraw(&env, what).await;
        });

        if let Ok(lines) = answered {
            assert_ne!(lines[1], "ok:true", "{what:?} {lines:?}");
        }
    }
}
