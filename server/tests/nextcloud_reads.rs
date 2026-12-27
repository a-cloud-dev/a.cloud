use crate::support;
use laravel::testing::prelude::*;
use serde_json::Value;

#[laravel::test(app = support::app)]
async fn a_client_that_asks_whether_it_reaches_the_server_gets_204(app: Application) {
    for path in ["/index.php/204", "/204"] {
        let answer = app.get(path).await;

        answer.assert_status(204);
        assert_eq!(answer.text(), "");
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Text,
    Number,
    Switch,
    List,
    Other,
}

fn kind(value: Option<&Value>) -> Kind {
    match value {
        Some(Value::String(_)) => Kind::Text,
        Some(Value::Number(_)) => Kind::Number,
        Some(Value::Bool(_)) => Kind::Switch,
        Some(Value::Array(_)) => Kind::List,
        _ => Kind::Other,
    }
}

#[laravel::test(app = support::app)]
async fn capabilities_have_what_the_apps_cannot_do_without(app: Application) {
    let read = [
        ("version/major", Kind::Number),
        ("version/minor", Kind::Number),
        ("version/micro", Kind::Number),
        ("version/string", Kind::Text),
        ("version/edition", Kind::Text),
        ("capabilities/core/pollinterval", Kind::Number),
        ("capabilities/files/bigfilechunking", Kind::Switch),
        ("capabilities/files/forbidden_filenames", Kind::List),
        (
            "capabilities/files/forbidden_filename_characters",
            Kind::List,
        ),
        ("capabilities/files_sharing/public/enabled", Kind::Switch),
        (
            "capabilities/files_sharing/public/password/enforced",
            Kind::Switch,
        ),
        (
            "capabilities/files_sharing/public/expire_date/enabled",
            Kind::Switch,
        ),
        ("capabilities/files_sharing/user/send_mail", Kind::Switch),
        ("capabilities/files_sharing/resharing", Kind::Switch),
        (
            "capabilities/files_sharing/federation/outgoing",
            Kind::Switch,
        ),
        (
            "capabilities/files_sharing/federation/incoming",
            Kind::Switch,
        ),
        ("capabilities/groupfolders/hasGroupFolders", Kind::Switch),
        ("capabilities/theming/name", Kind::Text),
        ("capabilities/theming/slogan", Kind::Text),
        ("capabilities/theming/color", Kind::Text),
    ];

    for root in ["/ocs/v1.php", "/ocs/v2.php"] {
        let answer = app
            .get(format!("{root}/cloud/capabilities?format=json"))
            .await;
        answer.assert_ok();
        let ocs = answer.json()["ocs"].clone();

        assert_eq!(ocs["meta"]["status"], "ok", "{root}");
        for (path, expected) in &read {
            let found = kind(ocs["data"].pointer(&format!("/{path}")));
            assert_eq!(found, *expected, "{root} {path}");
        }
    }
}
