use acloud_core::iam::{Condition, Effect, Principal, RuleFields};
use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
use acloud_core::testing::filing::Put;
use acloud_core::testing::history::versions;
use acloud_files::Permissions;
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, files};

const PROPS: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:prop><d:getetag/><oc:permissions/><oc:checksums/></d:prop></d:propfind>"#;
const FILE: &str = "/remote.php/dav/files/bob/docs/a.txt";
const SUM: &str = "SHA1:a9993e364706816aba3e25717850c26c9cd0d89d";

struct Denied {
    harness: Harness,
    secret: String,
    bob: i64,
    node: i64,
}

impl Denied {
    async fn new(pool: PgPool) -> Self {
        let harness = Harness::new(pool).await;
        let (bob, secret) = harness.second_user("bob").await;
        harness.send("MKCOL", &files("docs"), &[], "").await;
        let headers = [("oc-checksum", SUM)];
        harness
            .send("PUT", &files("docs/a.txt"), &headers, "abc")
            .await;
        let (cloud, ann) = (&harness.cloud, harness.user.id);
        let docs = cloud.files().resolve(ann, &["docs".to_owned()]).await;
        let docs = docs.unwrap().node.id;
        let node = cloud.files().children(ann, docs).await.unwrap()[0].node.id;
        let terms = ShareTerms {
            permissions: Permissions::ALL,
            expires_at: None,
            password: PasswordChange::Keep,
        };
        let shared = cloud
            .shares
            .create(ann, docs, NewGrantee::User(bob.id), terms);
        shared.await.unwrap();
        Self {
            bob: bob.id,
            harness,
            secret,
            node,
        }
    }

    async fn deny_reading(&self) {
        let rule = RuleFields {
            name: "No reading".to_owned(),
            description: String::new(),
            effect: Effect::Deny,
            actions: vec!["files.node.read".to_owned()],
            principal: Some(Principal::User(self.bob)),
            scope: None,
            condition: Condition::Always,
            enabled: true,
        };
        let iam = &self.harness.cloud.iam;
        iam.create_rule(&self.harness.cloud.by(self.harness.user.id), &rule)
            .await
            .unwrap();
    }

    async fn send(&self, method: &str, headers: &[(&str, &str)], body: &str) -> StatusCode {
        let sent =
            self.harness
                .send_as("bob", &self.secret, method, FILE, headers, body.to_owned());
        sent.await.status
    }

    async fn listed(&self) -> String {
        let headers = [("depth", "1")];
        let folder = "/remote.php/dav/files/bob/docs/";
        let sent = self
            .harness
            .send_as("bob", &self.secret, "PROPFIND", folder, &headers, PROPS);
        sent.await.text()
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_file_nobody_may_read_stays_listed_and_answers_403(pool: PgPool) {
    let denied = Denied::new(pool).await;
    assert_eq!(denied.send("GET", &[], "").await, StatusCode::OK);
    assert!(denied.listed().await.contains(SUM));
    denied.deny_reading().await;

    for (method, headers) in [
        ("GET", &[][..]),
        ("HEAD", &[][..]),
        ("GET", &[("range", "bytes=0-1")][..]),
        ("GET", &[("if-none-match", "*")][..]),
        (
            "COPY",
            &[("destination", "/remote.php/dav/files/bob/b.txt")][..],
        ),
    ] {
        let status = denied.send(method, headers, "").await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {headers:?}");
    }
    let listed = denied.listed().await;
    assert!(listed.contains("/docs/a.txt</d:href>"), "{listed}");
    assert!(!listed.contains(SUM));
    let rights = listed.matches("<oc:permissions>").count();
    let kept = listed
        .split("<oc:permissions>")
        .skip(1)
        .filter(|rest| rest.split('<').next().unwrap().contains('G'))
        .count();
    assert_eq!((rights, kept), (2, 2), "{listed}");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn who_may_write_and_not_read_overwrites_the_file_itself_and_not_its_name(pool: PgPool) {
    let denied = Denied::new(pool).await;
    denied.deny_reading().await;
    let put = denied.send("PUT", &[], "new").await;
    assert_eq!(put, StatusCode::FORBIDDEN);

    let cloud = &denied.harness.cloud;
    let etag = cloud.files().find(denied.bob, denied.node).await.unwrap();
    let etag = etag.node.etag;
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>("new".into())]);
    let (blob, _) = cloud.blobs.store(stream, None, ()).await.unwrap();
    let blob = Put::new(0, "", blob).blob;
    let saved = cloud
        .files()
        .save_node(denied.bob, denied.node, blob, &etag, None)
        .await;
    assert!(saved.is_ok());
    let owner = denied.harness.user.id;
    let versions = versions(cloud, owner, denied.node).await.unwrap();
    assert_eq!(versions.len(), 1);
    let read = denied.harness.get_text(&files("docs/a.txt")).await;
    assert_eq!(read, "new");
}
