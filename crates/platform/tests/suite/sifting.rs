use crate::finding::keep_out;
use crate::harness::{Env, OTHER};
use crate::newest::{asked, named, pages, put};
use crate::search::index;

async fn sift(env: &Env, user: i64, query: &str, ids: &[&str]) -> String {
    let step = [&["sift", query], ids].concat();
    asked(env, user, &step).await
}

#[tokio::test(flavor = "multi_thread")]
async fn every_entry_is_told_apart_however_many_match() {
    let env = Env::new().await;
    pages(&env, &["p1"]).await;
    put(&env, &named(0..150, "p1"), |_| 1_000).await;
    let gliders: Vec<_> = named(150..180, "p1")
        .into_iter()
        .map(|(id, page, _)| (id, page, "Glider".to_owned()))
        .collect();
    put(&env, &gliders, |_| 2_000).await;

    let ids: Vec<String> = (0..180).map(|at| format!("e{at:04}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    for part in ids.chunks(90) {
        let (matching, others): (Vec<&str>, Vec<&str>) = part.iter().partition(|id| **id < "e0150");
        let wanted = format!("ok:{}|{}", matching.join(","), others.join(","));
        assert_eq!(sift(&env, env.ada, "hangar", part).await, wanted);
    }
    let loose = ["e0001", "e0002", "e0150"];
    for (query, wanted) in [
        ("hang", "ok:e0001,e0002|e0150"),
        ("body -glider", "ok:e0001,e0002|e0150"),
        ("\"hangar 1\"", "ok:e0001|e0002,e0150"),
    ] {
        assert_eq!(sift(&env, env.ada, query, &loose).await, wanted, "{query}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_not_known_is_in_neither_list() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    pages(&env, &["p1", "p2"]).await;
    put(&env, &named(0..2, "p1"), |_| 1_000).await;
    put(&env, &named(2..4, "p2"), |_| 1_000).await;
    let ids = ["e0000", "e0001", "e0002", "e0003", "nobody"];
    let all = "ok:e0000,e0001,e0002,e0003|";
    assert_eq!(sift(&env, env.ada, "hangar", &ids).await, all);

    assert_eq!(sift(&env, env.bob, "hangar", &ids).await, "ok:|");
    assert_eq!(sift(&env, env.bob, "glider", &ids).await, "ok:|");
    env.notes(&[
        &["grant", "page", "p1", &bob, "read"],
        &["grant", "page", "p2", &bob, "read"],
    ])
    .await;
    keep_out(&env, "p1").await;
    let theirs = sift(&env, env.bob, "glider", &ids).await;
    assert_eq!(theirs, "ok:|e0002,e0003");
    let step: &[&str] = &["sift", "hangar", "e0000", "e0001"];
    let other = env.run(OTHER, env.ada, "main", &[step]).await;
    assert_eq!(other, ["ok:|"]);

    env.notes(&[&["index", "e0000", "p1", "Glider"]]).await;
    let waiting = sift(&env, env.ada, "glider", &ids[..2]).await;
    assert_eq!(waiting, "ok:|e0001");
    index(&env).await;
    let taken_in = sift(&env, env.ada, "glider", &ids[..2]).await;
    assert_eq!(taken_in, "ok:e0000|e0001");
}

#[tokio::test(flavor = "multi_thread")]
async fn too_much_or_nothing_to_look_for_is_refused() {
    let env = Env::new().await;
    let ids: Vec<String> = (0..101).map(|at| format!("e{at}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let long = "a ".repeat(101);

    assert_eq!(sift(&env, env.ada, "hangar", &ids[..100]).await, "ok:|");
    for (query, ids, wanted) in [
        ("hangar", ids.as_slice(), "limit"),
        (&long, &ids[..1], "limit"),
        ("-hangar", &ids[..1], "invalid"),
        ("  ", &ids[..1], "invalid"),
    ] {
        let answer = sift(&env, env.ada, query, ids).await;
        assert!(answer.contains(wanted), "{query}: {answer}");
        assert!(!answer.starts_with("ok:"), "{query}: {answer}");
    }
}
