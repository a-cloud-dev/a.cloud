use acloud_base::Error;
use acloud_core::agents::{AgentApp, AgentSession, CALLS_PER_MINUTE, NewAgentToken, READ, WRITE};
use sqlx::PgPool;

use crate::common::*;

fn request(name: &str, scopes: i32, folders: &[i64], days: i64) -> NewAgentToken {
    NewAgentToken {
        apps: Vec::new(),
        name: name.to_owned(),
        scopes,
        folder_ids: folders.to_vec(),
        days,
    }
}

async fn session_for(
    w: &World,
    user: i64,
    folders: &[i64],
    scopes: i32,
) -> (AgentSession, i64, String) {
    let (token, secret) = w
        .cloud
        .agents
        .issue(user, request("claude", scopes, folders, 30))
        .await
        .unwrap();
    let session = w.cloud.agents.authenticate(&secret).await.unwrap();
    (session, token.id, secret)
}

#[sqlx::test]
async fn tokens_are_validated_when_they_are_issued(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    let note = file(&w, ann, docs, "n.txt", "x").await.node.id;
    let secret_dir = dir(&w, bob, root_id(&w, bob).await, "private")
        .await
        .node
        .id;
    let issue = |new: NewAgentToken| w.cloud.agents.issue(ann, new);

    assert!(matches!(
        issue(request("", READ, &[docs], 30)).await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        issue(request("a", WRITE, &[docs], 30)).await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        issue(request("a", READ | 8, &[docs], 30)).await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        issue(request("a", READ, &[], 30)).await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        issue(request("a", READ, &[docs], 366)).await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        issue(request("a", READ, &[note], 30)).await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        issue(request("a", READ, &[secret_dir], 30)).await,
        Err(Error::NotFound)
    ));
    assert!(
        issue(request("a", READ | WRITE, &[docs], 365))
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn a_token_works_until_it_is_revoked_expires_or_its_owner_is_disabled(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let docs = dir(&w, ann, root_id(&w, ann).await, "docs").await.node.id;
    let (_, id, secret) = session_for(&w, ann, &[docs], READ).await;

    assert!(matches!(
        w.cloud.agents.authenticate("acm_wrong").await,
        Err(Error::Unauthorized)
    ));
    assert_eq!(
        w.cloud.agents.list(ann).await.unwrap()[0].folders[0].name,
        "docs"
    );

    sqlx::query("UPDATE agent_tokens SET expires_at = 1 WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    assert!(matches!(
        w.cloud.agents.authenticate(&secret).await,
        Err(Error::Unauthorized)
    ));
    sqlx::query("UPDATE agent_tokens SET expires_at = expires_at + 99999999999 WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .unwrap();
    assert!(w.cloud.agents.authenticate(&secret).await.is_ok());

    sqlx::query("UPDATE users SET is_disabled = TRUE WHERE id = $1")
        .bind(ann)
        .execute(&w.db)
        .await
        .unwrap();
    assert!(matches!(
        w.cloud.agents.authenticate(&secret).await,
        Err(Error::Unauthorized)
    ));
    sqlx::query("UPDATE users SET is_disabled = FALSE WHERE id = $1")
        .bind(ann)
        .execute(&w.db)
        .await
        .unwrap();

    w.cloud.agents.revoke(ann, id).await.unwrap();
    assert!(matches!(
        w.cloud.agents.authenticate(&secret).await,
        Err(Error::Unauthorized)
    ));
    assert!(matches!(
        w.cloud.agents.revoke(ann, id).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn only_the_owner_sees_and_revokes_a_token(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let docs = dir(&w, ann, root_id(&w, ann).await, "docs").await.node.id;
    let (_, id, _) = session_for(&w, ann, &[docs], READ).await;

    assert!(w.cloud.agents.list(bob).await.unwrap().is_empty());
    assert!(matches!(
        w.cloud.agents.revoke(bob, id).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn access_is_confined_to_the_chosen_folders_and_everything_below(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    let deep = dir(&w, ann, docs, "deep").await.node.id;
    let inside = file(&w, ann, deep, "a.txt", "a").await.node.id;
    let other = dir(&w, ann, root, "other").await.node.id;
    let outside = file(&w, ann, other, "b.txt", "b").await.node.id;
    let (session, _, _) = session_for(&w, ann, &[docs], READ).await;

    for allowed in [docs, deep, inside] {
        assert!(
            w.cloud.agents.allows(&session, allowed).await.unwrap(),
            "{allowed}"
        );
    }
    for refused in [root, other, outside] {
        assert!(
            !w.cloud.agents.allows(&session, refused).await.unwrap(),
            "{refused}"
        );
    }
    assert_eq!(w.cloud.agents.roots(&session).await.unwrap(), [docs]);
}

#[sqlx::test]
async fn calls_are_recorded_with_the_agent_name_and_rate_limited(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let docs = dir(&w, ann, root_id(&w, ann).await, "docs").await.node.id;
    let (session, _, _) = session_for(&w, ann, &[docs], READ).await;

    w.cloud
        .agents
        .record(&session, "read_text_file", "file 7, 12 bytes", "ok")
        .await
        .unwrap();
    let calls = w.cloud.agents.calls(ann, 10).await.unwrap();
    assert_eq!(
        (calls[0].agent_name.as_str(), calls[0].tool.as_str()),
        ("claude", "read_text_file")
    );

    let mut tasks = Vec::new();
    for _ in 0..2 * CALLS_PER_MINUTE {
        let (agents, base) = (w.cloud.agents.clone(), w.cloud.base.clone());
        let session = session.clone();
        tasks.push(tokio::spawn(async move {
            agents.take_call(&base, &session).await.is_ok()
        }));
    }
    let mut taken = 0;
    for task in tasks {
        taken += i32::from(task.await.unwrap());
    }
    assert_eq!(taken, CALLS_PER_MINUTE);
}

#[sqlx::test]
async fn whatever_ends_app_passwords_also_ends_agent_tokens(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let cat = user(&w, "cat").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(ann)
        .execute(&w.db)
        .await
        .unwrap();
    let mut secrets = Vec::new();
    for owner in [ann, bob, cat] {
        let docs = dir(&w, owner, root_id(&w, owner).await, "docs")
            .await
            .node
            .id;
        secrets.push(session_for(&w, owner, &[docs], READ).await.2);
    }

    w.cloud.identity.sessions.end_all_apps(ann).await.unwrap();
    w.cloud
        .identity
        .factors
        .reset_all(&acloud_core::iam::By::System("test"), bob)
        .await
        .unwrap();
    w.cloud
        .users
        .remove(
            &acloud_core::iam::By::System("test"),
            cat,
            acloud_core::users::deletion::Fate::Keep,
            30,
        )
        .await
        .unwrap();

    for secret in &secrets {
        assert!(matches!(
            w.cloud.agents.authenticate(secret).await,
            Err(Error::Unauthorized)
        ));
    }
    let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM agent_tokens")
        .fetch_one(&w.db)
        .await
        .unwrap();
    assert_eq!(remaining, 0);
}

#[sqlx::test]
async fn the_granted_folder_is_not_below_itself_and_trashed_items_are_out_of_reach(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let docs = dir(&w, ann, root_id(&w, ann).await, "docs").await.node.id;
    let inner = dir(&w, ann, docs, "inner").await.node.id;
    let note = file(&w, ann, inner, "n.txt", "x").await.node.id;
    let (session, _, _) = session_for(&w, ann, &[docs], READ | WRITE).await;

    assert!(w.cloud.agents.allows(&session, docs).await.unwrap());
    assert!(!w.cloud.agents.allows_below(&session, docs).await.unwrap());
    assert!(w.cloud.agents.allows_below(&session, inner).await.unwrap());
    w.cloud.files().trash(ann, inner).await.unwrap();
    assert!(!w.cloud.agents.allows(&session, inner).await.unwrap());
    assert!(!w.cloud.agents.allows(&session, note).await.unwrap());
}

#[sqlx::test]
async fn old_calls_are_pruned_and_recent_ones_stay(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let docs = dir(&w, ann, root_id(&w, ann).await, "docs").await.node.id;
    let (session, _, _) = session_for(&w, ann, &[docs], READ).await;
    for _ in 0..3 {
        w.cloud
            .agents
            .record(&session, "list_folder", "x", "ok")
            .await
            .unwrap();
    }
    sqlx::query("UPDATE agent_calls SET created_at = created_at - 100 * 86400 WHERE id = (SELECT min(id) FROM agent_calls)")
        .execute(&w.db)
        .await
        .unwrap();

    let removed = w
        .cloud
        .agents
        .prune_calls(acloud_base::secret::unix_now() - 90 * 86400)
        .await
        .unwrap();

    assert_eq!(removed, 1);
    assert_eq!(w.cloud.agents.calls(ann, 10).await.unwrap().len(), 2);
}

#[sqlx::test]
async fn apps_are_chosen_one_by_one_and_none_is_chosen_at_first(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    let chosen = |plugin: &str, may_write| AgentApp {
        plugin: plugin.to_owned(),
        may_write,
    };

    let (session, id, _) = session_for(&w, ann, &[docs], READ).await;
    assert_eq!(
        w.cloud.agents.chosen_apps(session.token_id).await.unwrap(),
        []
    );
    assert!(w.cloud.agents.find(ann, id).await.unwrap().apps.is_empty());

    for (apps, scopes) in [
        (vec![chosen("wiki", true)], READ),
        (
            vec![chosen("wiki", false), chosen("wiki", true)],
            READ | WRITE,
        ),
        (vec![chosen("not-installed", false)], READ),
    ] {
        let wanted = NewAgentToken {
            apps,
            ..request("claude", scopes, &[docs], 30)
        };
        let refused = w.cloud.agents.issue(ann, wanted).await;
        assert!(matches!(refused, Err(Error::Invalid { .. })));
    }
}
