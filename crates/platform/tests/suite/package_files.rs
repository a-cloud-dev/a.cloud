use crate::harness::{Env, NOTES, OTHER, SCOPE};
use crate::manifest::manifest;
use crate::updating::update;

async fn edition(env: &Env, path: &str) -> String {
    let line = env.notes(&[&["brought", path]]).await.remove(0);
    let start = format!("ok:{path} ");
    let shown = line
        .strip_prefix(&start)
        .unwrap_or_else(|| panic!("{line}"));
    shown.split(' ').nth(1).unwrap().to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_lists_and_reads_the_files_of_its_package_in_parts() {
    let env = Env::new().await;
    let words = blake3::hash(b"words of notes 1.0.0").to_hex().to_string();

    let lines = env
        .notes(&[
            &["brought-list", "", "200"],
            &["brought-list", "model.bin", "1"],
            &["brought", "words/en.txt"],
            &["brought-read", "words/en.txt", &words, "0", "5"],
            &["brought-read", "words/en.txt", &words, "9", "9999999"],
            &["brought-read", "words/en.txt", &words, "999", "5"],
        ])
        .await;

    assert_eq!(
        lines,
        [
            "ok:model.bin,words/en.txt".to_owned(),
            "ok:words/en.txt".to_owned(),
            format!("ok:words/en.txt 20 {words}"),
            "ok:words".to_owned(),
            "ok:notes 1.0.0".to_owned(),
            "ok:".to_owned(),
        ]
    );
    let outside = env.run(NOTES, env.ada, "acme", &[&["brought-list", "", "0"]]);
    assert!(outside.await[0].starts_with("err:limit"));
}

#[tokio::test(flavor = "multi_thread")]
async fn no_path_reaches_anything_but_a_file_of_the_own_package() {
    let env = Env::new().await;

    for path in [
        "",
        "words",
        "words/",
        "/words/en.txt",
        "./words/en.txt",
        "words/../words/en.txt",
        "../manifest.toml",
        "WORDS/en.txt",
        "%",
        "words/en.txt\0",
        "of-other.txt",
    ] {
        let line = env.notes(&[&["brought", path]]).await.remove(0);
        assert!(line.starts_with("err:"), "{path:?}: {line}");
    }
    let other = env.run(OTHER, env.ada, SCOPE, &[&["brought", "words/en.txt"]]);
    let own = edition(&env, "words/en.txt").await;
    assert!(!other.await[0].contains(&own));
}

#[tokio::test(flavor = "multi_thread")]
async fn after_an_update_an_old_edition_is_refused_unless_the_file_stayed_the_same() {
    let mut env = Env::new().await;
    let words = edition(&env, "words/en.txt").await;
    let model = edition(&env, "model.bin").await;

    update(&mut env, NOTES, &manifest()).await;

    let lines = env
        .notes(&[
            &["brought-read", "words/en.txt", &words, "0", "5"],
            &["brought-read", "model.bin", &model, "0", "5"],
        ])
        .await;
    assert!(lines[0].starts_with("err:conflict"), "{}", lines[0]);
    assert_eq!(lines[1], "ok:model");
    assert_ne!(edition(&env, "words/en.txt").await, words);
}
