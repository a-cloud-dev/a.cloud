use std::time::Duration;

use acloud_base::Ask;
use acloud_base::audit::{Filter, Recorded, search as audited};
use acloud_core::iam::By;
use acloud_core::identity::{ProviderForm, Resolution, SsoClaims};
use acloud_core::users::UserUpdate;
use acloud_people::position::PositionChange;
use acloud_runtime::Identity;

use crate::harness::{Env, NOTES};

const DENIED: &str = "err:denied:";

async fn placed(env: &Env, person: i64, title: &str, department: &str) {
    let found = env.cloud.users.find(person).await.unwrap();
    let same = UserUpdate {
        display_name: found.display_name,
        email: found.email,
        is_admin: found.is_admin,
        is_disabled: found.is_disabled,
        quota_bytes: found.quota_bytes,
    };
    let change = PositionChange {
        title: Some(title.to_owned()),
        department: Some(department.to_owned()),
    };
    env.cloud
        .users
        .update_with(&By::System("test"), person, &same, &change)
        .await
        .unwrap();
}

async fn by_hand(env: &Env, person: i64, steps: &[&[&str]]) -> Vec<String> {
    let mut call = env.invocation(NOTES, person, "main", steps);
    call.caller.is_by_hand = true;
    env.call(call, Duration::from_secs(20)).await.unwrap()
}

async fn signed_on(env: &Env, title: &str) -> i64 {
    let form = ProviderForm {
        slug: "main".into(),
        label: "Company".into(),
        issuer: "https://idp.example.test".into(),
        client_id: "acloud".into(),
        scopes: "openid".into(),
        is_enabled: true,
        auto_create: true,
        link_by_verified_email: false,
        allowed_domains: Vec::new(),
        allowed_groups: Vec::new(),
        claim_username: String::new(),
        claim_display_name: String::new(),
        claim_email: String::new(),
        claim_quota: None,
        claim_groups: None,
        claim_admin: None,
        claim_title: Some("title".into()),
        claim_department: None,
        admin_values: Vec::new(),
        sync_groups: false,
        provider_handles_second_factor: false,
    };
    let identity = &env.cloud.identity;
    let provider = identity.providers.create(&form, None).await.unwrap();
    let claims = SsoClaims {
        issuer: form.issuer.clone(),
        subject: "carol".into(),
        username: Some("carol".into()),
        title: Some(title.into()),
        ..SsoClaims::default()
    };
    match identity.links.resolve(&provider, &claims, None).await {
        Ok(Resolution::SignedIn { user, .. }) => user.id,
        other => panic!("{other:?}"),
    }
}

async fn title(env: &Env, person: i64) -> String {
    env.cloud.users.find(person).await.unwrap().title
}

async fn trail(env: &Env) -> Vec<Recorded> {
    let filter = Filter {
        action: Some("person.position".into()),
        ..Filter::default()
    };
    let mut c = env.cloud.base.connection().await.unwrap();
    audited(&mut c, &filter, &Ask::first(50))
        .await
        .unwrap()
        .items
}

#[tokio::test(flavor = "multi_thread")]
async fn titles_and_departments_come_wherever_names_come_and_no_further() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    placed(&env, env.bob, "Cook", "Kitchen").await;
    let ask: &[&str] = &["positions", &bob, "999999", &ada, "x"];

    assert_eq!(env.notes(&[ask]).await, ["ok:Cook/Kitchen,none,/,none"]);

    let as_itself = async || {
        let mut call = env.invocation(NOTES, env.ada, "main", &[ask]);
        call.caller.identity = Identity::Service(NOTES.into());
        env.call(call, Duration::from_secs(20)).await.unwrap()
    };
    assert_eq!(as_itself().await, ["ok:none,none,none,none"]);

    let group = acloud_core::testing::groups::create(&env.cloud, "Cooks")
        .await
        .unwrap()
        .id;
    acloud_core::testing::groups::set_members(&env.cloud, group, &[env.bob])
        .await
        .unwrap();
    let team = format!("group:{group}");
    env.notes(&[
        &["register", "page", "p1"],
        &["grant", "page", "p1", &team, "read"],
    ])
    .await;
    assert_eq!(as_itself().await, ["ok:Cook/Kitchen,none,none,none"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_administrator_changes_a_title_in_an_app_and_the_log_names_both() {
    let env = Env::new().await;
    let bob = env.bob.to_string();

    let lines = by_hand(
        &env,
        env.ada,
        &[
            &["changeable", &bob, "999999"],
            &["position", &bob, "Cook", "-"],
            &["position", &bob, "Cook", "-"],
            &["positions", &bob],
            &["position", "999999", "Cook", "-"],
        ],
    )
    .await;

    assert_eq!(
        lines,
        [
            "ok:true/true,none",
            "ok:",
            "ok:",
            "ok:Cook/",
            "err:not-found:"
        ]
    );
    let rows = trail(&env).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].actor_id, Some(env.ada));
    assert_eq!(rows[0].details["app"], NOTES);
    assert_eq!(rows[0].details["title"], "Cook");
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_but_an_administrator_at_the_app_changes_a_title() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    let step: &[&str] = &["position", &bob, "Boss", "-"];
    let ask: &[&str] = &["changeable", &bob];

    assert_eq!(by_hand(&env, env.bob, &[step, ask]).await, [DENIED; 2]);
    assert_eq!(env.notes(&[step]).await, [DENIED]);

    let mut guest = env.invocation(NOTES, env.ada, "main", &[step, ask]);
    guest.caller.is_by_hand = true;
    guest.caller.is_guest = true;
    let mut itself = env.invocation(NOTES, env.ada, "main", &[step, ask]);
    itself.caller.is_by_hand = true;
    itself.caller.identity = Identity::Service(NOTES.into());
    let mut reading = env.invocation(NOTES, env.ada, "main", &[step]);
    reading.caller.is_by_hand = true;
    reading.caller.read_only = true;
    for call in [guest, itself, reading] {
        let lines = env.call(call, Duration::from_secs(20)).await.unwrap();
        assert!(lines.iter().all(|line| line == DENIED), "{lines:?}");
    }

    assert_eq!(title(&env, env.bob).await, "");
    assert!(trail(&env).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_title_is_not_changed_inside_a_transaction_and_what_sign_on_delivers_stays() {
    let env = Env::migrated().await;
    let carol = signed_on(&env, "Cook").await.to_string();
    let long = "x".repeat(101);

    let lines = by_hand(
        &env,
        env.ada,
        &[
            &["changeable", &carol],
            &["position", &carol, "Boss", "-"],
            &["position", &carol, "-", &long],
            &["begin"],
            &["position", &carol, "-", "Kitchen"],
            &["rollback"],
            &["position", &carol, "-", "Kitchen"],
        ],
    )
    .await;

    assert_eq!(lines[0], "ok:false/true");
    assert_eq!(lines[1], "err:invalid:title: delivered by single sign-on");
    assert!(lines[2].contains("100"), "{lines:?}");
    assert_eq!(lines[4], "err:invalid:not inside a transaction");
    assert_eq!(lines[6], "ok:");
}
