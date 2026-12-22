use std::time::Instant;

use crate::harness::Env;

async fn measure(env: &Env, label: &str, steps: &[&[&str]]) {
    env.notes(steps).await;
    let mut took = Vec::new();
    for _ in 0..200 {
        let start = Instant::now();
        let lines = env.notes(steps).await;
        took.push(start.elapsed());
        assert!(
            lines.iter().all(|line| line.starts_with("ok:")),
            "{lines:?}"
        );
    }
    took.sort_unstable();
    let report = format!(
        "{label}: median {:?}, p95 {:?} (measured under load)\n",
        took[took.len() / 2],
        took[took.len() * 95 / 100]
    );
    std::io::Write::write_all(&mut std::io::stdout(), report.as_bytes()).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run on request"]
async fn warm_calls() {
    let env = Env::migrated().await;
    let add = "INSERT INTO notes (title) VALUES ('bench')";
    env.notes(&[&["x", add]]).await;
    let select: &[&[&str]] = &[&["q", "SELECT title FROM notes WHERE id = $1", "i:1"]];
    let change = "UPDATE notes SET title = 'x' WHERE id = $1";
    let transaction: &[&[&str]] = &[
        &["begin"],
        &["x", change, "i:1"],
        &["q", "SELECT title FROM notes WHERE id = $1", "i:1"],
        &["x", change, "i:1"],
        &["commit"],
    ];

    measure(&env, "one indexed select", select).await;
    measure(&env, "transaction of three statements", transaction).await;
}
