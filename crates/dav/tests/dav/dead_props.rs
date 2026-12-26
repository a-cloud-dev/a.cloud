use acloud_base::Ctx;
use acloud_core::Cloud;
use acloud_files::properties;
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, files};

const LITMUS: &str = "http://example.com/neon/litmus/";

fn patch(sets: &str, removes: &str) -> String {
    let set = if sets.is_empty() {
        String::new()
    } else {
        format!("<d:set><d:prop>{sets}</d:prop></d:set>")
    };
    let remove = if removes.is_empty() {
        String::new()
    } else {
        format!("<d:remove><d:prop>{removes}</d:prop></d:remove>")
    };
    format!(r#"<d:propertyupdate xmlns:d="DAV:">{set}{remove}</d:propertyupdate>"#)
}

fn ask(names: &str) -> String {
    format!(r#"<d:propfind xmlns:d="DAV:"><d:prop>{names}</d:prop></d:propfind>"#)
}

async fn set(harness: &Harness, path: &str, sets: &str) -> String {
    let reply = harness
        .send("PROPPATCH", &files(path), &[], patch(sets, ""))
        .await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS, "{}", reply.text());
    reply.text()
}

async fn get(harness: &Harness, path: &str, names: &str) -> String {
    harness
        .propfind(&files(path), "0", &ask(names))
        .await
        .text()
}

async fn dead(cloud: &Cloud, person: i64, nodes: &[i64]) -> acloud_base::Result<usize> {
    let mut c = cloud.base.connection().await?;
    let found = properties::list(&mut c, &Ctx::person(person, &cloud.iam), nodes).await?;
    Ok(found.values().map(Vec::len).sum())
}

#[sqlx::test(migrations = "../core/migrations")]
async fn arbitrary_properties_are_stored_replaced_and_removed(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let one = format!(r#"<p1 xmlns="{LITMUS}">value1</p1>"#);
    assert!(
        set(&harness, "a.txt", &one)
            .await
            .contains("HTTP/1.1 200 OK")
    );
    let found = get(&harness, "a.txt", &format!(r#"<p1 xmlns="{LITMUS}"/>"#)).await;
    assert!(
        found.contains(&format!(r#"<p1 xmlns="{LITMUS}">value1</p1>"#)),
        "{found}"
    );
    set(
        &harness,
        "a.txt",
        &format!(r#"<p1 xmlns="{LITMUS}">other &amp; &lt;new&gt;</p1>"#),
    )
    .await;
    let replaced = get(&harness, "a.txt", &format!(r#"<p1 xmlns="{LITMUS}"/>"#)).await;
    assert!(replaced.contains("other &amp; &lt;new&gt;") && !replaced.contains("value1"));
    let removal = harness
        .send(
            "PROPPATCH",
            &files("a.txt"),
            &[],
            patch("", &format!(r#"<p1 xmlns="{LITMUS}"/>"#)),
        )
        .await;
    assert!(removal.text().contains("200 OK"));
    let gone = get(&harness, "a.txt", &format!(r#"<p1 xmlns="{LITMUS}"/>"#)).await;
    assert!(gone.contains("404 Not Found"));
    let again = harness
        .send(
            "PROPPATCH",
            &files("a.txt"),
            &[],
            patch("", &format!(r#"<p1 xmlns="{LITMUS}"/>"#)),
        )
        .await;
    assert!(again.text().contains("200 OK"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn unusual_names_namespaces_and_values_round_trip(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let sets = format!(
        r#"<nonamespace xmlns="">random</nonamespace><high-unicode-{{}} xmlns="{LITMUS}">v</high-unicode-{{}}><valns xmlns="{LITMUS}"><inner xmlns="urn:inner">deep</inner> tail</valns><z:win xmlns:z="urn:schemas-microsoft-com:">Mon, 01 Jan 2024</z:win>"#
    )
    .replace("{}", "\u{10000}");
    assert!(set(&harness, "a.txt", &sets).await.contains("200 OK"));
    let names = format!(
        r#"<nonamespace xmlns=""/><high-unicode-{c} xmlns="{LITMUS}"/><valns xmlns="{LITMUS}"/><w xmlns="urn:schemas-microsoft-com:"/><win xmlns="urn:schemas-microsoft-com:"/>"#,
        c = '\u{10000}'
    );
    let xml = get(&harness, "a.txt", &names).await;
    assert!(
        xml.contains(r#"<nonamespace xmlns="">random</nonamespace>"#),
        "{xml}"
    );
    assert!(xml.contains(&format!(
        r#"<high-unicode-{c} xmlns="{LITMUS}">v</high-unicode-{c}>"#,
        c = '\u{10000}'
    )));
    assert!(xml.contains(r#"<inner xmlns="urn:inner">deep</inner> tail"#));
    assert!(xml.contains(r#"<win xmlns="urn:schemas-microsoft-com:">Mon, 01 Jan 2024</win>"#));
    assert!(
        xml.contains(r#"<w xmlns="urn:schemas-microsoft-com:"/></d:prop><d:status>HTTP/1.1 404"#)
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn many_namespaces_in_one_request(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let letters = ["a", "b", "c", "d", "e"];
    let sets: String = letters
        .iter()
        .map(|ns| format!(r#"<somename xmlns="http://example.com/{ns}">{ns}</somename>"#))
        .collect();
    set(&harness, "a.txt", &sets).await;
    let names: String = letters
        .iter()
        .map(|ns| format!(r#"<somename xmlns="http://example.com/{ns}"/>"#))
        .collect();
    let xml = get(&harness, "a.txt", &names).await;
    for ns in letters {
        assert!(xml.contains(&format!(
            r#"<somename xmlns="http://example.com/{ns}">{ns}</somename>"#
        )));
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn allprop_and_propname_include_stored_properties(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    set(&harness, "a.txt", r#"<p xmlns="urn:x">stored</p>"#).await;
    let all = harness.propfind(&files("a.txt"), "0", "").await.text();
    assert!(all.contains(r#"<p xmlns="urn:x">stored</p>"#));
    let names = r#"<d:propfind xmlns:d="DAV:"><d:propname/></d:propfind>"#;
    let listed = harness.propfind(&files("a.txt"), "0", names).await.text();
    assert!(listed.contains(r#"<p xmlns="urn:x"/>"#) && !listed.contains("stored"));
}

#[sqlx::test(migrations = "../core/migrations")]
async fn properties_follow_moves_copies_and_die_with_the_node(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.send("MKCOL", &files("d"), &[], "").await;
    harness.put("d/f.txt", "x").await;
    set(&harness, "d", r#"<p xmlns="urn:x">dir</p>"#).await;
    set(&harness, "d/f.txt", r#"<p xmlns="urn:x">file</p>"#).await;
    let q = r#"<p xmlns="urn:x"/>"#;
    let to = |name: &str| [("destination", format!("/remote.php/dav/files/alice/{name}"))];
    let copy = to("copy");
    let copied = harness
        .send("COPY", &files("d"), &[("destination", &copy[0].1)], "")
        .await;
    assert_eq!(copied.status, StatusCode::CREATED);
    assert!(get(&harness, "copy", q).await.contains(">dir</p>"));
    assert!(get(&harness, "copy/f.txt", q).await.contains(">file</p>"));
    set(&harness, "copy/f.txt", r#"<p xmlns="urn:x">changed</p>"#).await;
    assert!(get(&harness, "d/f.txt", q).await.contains(">file</p>"));
    let moved = to("moved");
    assert_eq!(
        harness
            .send("MOVE", &files("d"), &[("destination", &moved[0].1)], "")
            .await
            .status,
        StatusCode::CREATED
    );
    assert!(get(&harness, "moved", q).await.contains(">dir</p>"));
    assert!(get(&harness, "moved/f.txt", q).await.contains(">file</p>"));
    let mut ids = Vec::new();
    for path in ["moved", "moved/f.txt", "copy", "copy/f.txt"] {
        let segments: Vec<String> = path.split('/').map(str::to_owned).collect();
        ids.push(
            harness
                .cloud
                .files()
                .resolve(harness.user.id, &segments)
                .await
                .unwrap()
                .node
                .id,
        );
    }
    let stored = |harness: &Harness| {
        let ids = ids.clone();
        let user = harness.user.id;
        let cloud = harness.cloud.clone();
        async move { dead(&cloud, user, &ids).await.unwrap() }
    };
    assert_eq!(stored(&harness).await, 4);
    harness.send("DELETE", &files("moved"), &[], "").await;
    harness
        .cloud
        .files()
        .purge(harness.user.id, ids[0])
        .await
        .unwrap();
    assert_eq!(stored(&harness).await, 2);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn properties_are_private_to_each_user(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    set(&harness, "a.txt", r#"<p xmlns="urn:x">mine</p>"#).await;
    let id = harness
        .cloud
        .files()
        .resolve(harness.user.id, &["a.txt".to_owned()])
        .await
        .unwrap()
        .node
        .id;
    let own = dead(&harness.cloud, harness.user.id, &[id]).await.unwrap();
    assert_eq!(own, 1);
    let (bob, _) = harness.second_user("bob").await;
    assert_eq!(dead(&harness.cloud, bob.id, &[id]).await.unwrap(), 0);
    let mut tx = harness.cloud.base.begin();
    let ctx = Ctx::person(bob.id, &harness.cloud.iam);
    let hidden = properties::change(&mut tx, &ctx, id, &[]).await;
    assert!(hidden.is_err(), "bob has no access to alice's file");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn limits_on_count_and_size_answer_507(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let many: String = (0..101)
        .map(|index| format!(r#"<p{index} xmlns="urn:x">v</p{index}>"#))
        .collect();
    let refused = set(&harness, "a.txt", &many).await;
    assert!(refused.contains("507 Insufficient Storage"));
    let none = get(&harness, "a.txt", r#"<p0 xmlns="urn:x"/>"#).await;
    assert!(
        none.contains("404 Not Found"),
        "nothing is stored when the batch is refused"
    );
    let fits: String = (0..100)
        .map(|index| format!(r#"<p{index} xmlns="urn:x">v</p{index}>"#))
        .collect();
    assert!(set(&harness, "a.txt", &fits).await.contains("200 OK"));
    let one_more = set(&harness, "a.txt", r#"<extra xmlns="urn:x">v</extra>"#).await;
    assert!(one_more.contains("507 Insufficient Storage"));
    harness.put("b.txt", "x").await;
    let huge = format!(r#"<big xmlns="urn:x">{}</big>"#, "v".repeat(70_000));
    assert!(
        set(&harness, "b.txt", &huge)
            .await
            .contains("507 Insufficient Storage")
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn reserved_namespaces_stay_closed_and_a_refusal_voids_the_batch(pool: PgPool) {
    let harness = Harness::new(pool).await;
    harness.put("a.txt", "x").await;
    let sets = r#"<fine xmlns="urn:x">1</fine><made-up xmlns="http://owncloud.org/ns">2</made-up>"#;
    let xml = set(&harness, "a.txt", sets).await;
    assert!(xml.contains("403 Forbidden") && xml.contains("424 Failed Dependency"));
    assert!(
        get(&harness, "a.txt", r#"<fine xmlns="urn:x"/>"#)
            .await
            .contains("404 Not Found")
    );
}
