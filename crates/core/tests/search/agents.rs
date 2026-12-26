use acloud_base::Ctx;
use acloud_rights::zones::{TrustContext, ZoneSnapshot};
use acloud_core::agents::{NewAgentToken, READ};
use acloud_search::Mode;
use sqlx::PgPool;

use crate::kit::*;

const OUTSIDE: usize = 150;

async fn token(w: &World, person: i64, folder: i64) -> i64 {
    let new = NewAgentToken {
        name: "agent".to_owned(),
        scopes: READ,
        folder_ids: vec![folder],
        apps: Vec::new(),
        days: 30,
    };
    let (_, secret) = w.cloud.agents.issue(person, new).await.unwrap();
    let session = w.cloud.agents.authenticate(&secret).await.unwrap();
    session.token_id
}

async fn seen(w: &World, ctx: &Ctx<'_>, word: &str, mode: Mode) -> Vec<i64> {
    let trust = TrustContext {
        zone_id: String::new(),
        zone_label: String::new(),
        rank: 0,
        bound_by_container: false,
    };
    let place = (&ZoneSnapshot::default(), &trust);
    let answer = w.cloud.find_in_trust(ctx, &asked(word, mode), place).await;
    hits(&answer.unwrap()).iter().map(|hit| hit.id).collect()
}

#[sqlx::test]
async fn an_agent_with_a_key_for_a_folder_finds_nothing_outside_it(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let root = root_id(&w, alice).await;
    let granted = dir(&w, alice, root, "Freigegeben").await.node.id;
    let words = "ein langer Satz mit protokoll in der Mitte und einem Ende";
    let inside = file(&w, alice, granted, "Unser Protokoll.txt", words).await;
    let secret = file(&w, alice, root, "Geheimnis.txt", "tresorcode").await;
    for number in 0..OUTSIDE {
        let name = format!("protokoll {number}.txt");
        file(&w, alice, root, &name, "protokoll protokoll protokoll").await;
    }
    while w.cloud.search.index_now().await.unwrap().done > 0 {}
    let key = token(&w, alice, granted).await;
    let person = Ctx::person(alice, &w.cloud.iam);
    let agent = Ctx::agent(alice, Some(key), &w.cloud.iam);

    for mode in [Mode::Instant, Mode::Full] {
        assert_eq!(seen(&w, &agent, "protokoll", mode).await, [inside.node.id]);
        assert!(seen(&w, &agent, "geheimnis", mode).await.is_empty());
        assert_eq!(seen(&w, &person, "geheimnis", mode).await, [secret.node.id]);
    }
    assert!(seen(&w, &agent, "tresorcode", Mode::Full).await.is_empty());
    let assistant = Ctx::agent(alice, None, &w.cloud.iam);
    let found = seen(&w, &assistant, "tresorcode", Mode::Full).await;
    assert_eq!(found, [secret.node.id]);
}
