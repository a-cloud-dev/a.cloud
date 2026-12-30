use acloud_base::audit::{Filter, search};
use acloud_base::{Ask, Ctx, Error};
use acloud_core::identity::{Provider, Resolution, SecretChange, SsoClaims, Told};
use acloud_core::users::import::parse;
use acloud_core::users::{User, UserFilter, UserUpdate};
use acloud_people::position::{PositionChange, set_own};
use acloud_people::{By, Client};
use sqlx::PgPool;

use crate::common::{World, user, world};
use crate::sso::{claims, form, provider, resolve};

const SYSTEM: By<'static> = By::System("test");

fn position(title: &str, department: &str) -> PositionChange {
    PositionChange {
        title: Some(title.to_owned()),
        department: Some(department.to_owned()),
    }
}

async fn written(w: &World, person: i64, change: &PositionChange) -> Result<User, Error> {
    let found = w.cloud.users.find(person).await?;
    let same = UserUpdate {
        display_name: found.display_name,
        email: found.email,
        is_admin: true,
        is_disabled: found.is_disabled,
        quota_bytes: found.quota_bytes,
    };
    w.cloud
        .users
        .update_with(&SYSTEM, person, &same, change)
        .await?;
    w.cloud.users.find(person).await
}

async fn signed_in(w: &World, p: &Provider, c: &SsoClaims) -> User {
    match resolve(w, p, c, None).await {
        Resolution::SignedIn { user, .. } => *user,
        other => panic!("{other:?}"),
    }
}

fn is_about<T: std::fmt::Debug>(found: Result<T, Error>, wanted: &str) -> bool {
    matches!(found, Err(Error::Invalid { field, .. }) if field == wanted)
}

#[sqlx::test]
async fn a_title_and_a_department_are_one_line_of_at_most_100_characters(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;

    let kept = written(&w, ann, &position(" Head of\nsales ", "Sales")).await;

    let kept = kept.unwrap();
    assert_eq!(
        (&*kept.title, &*kept.department),
        ("Head of sales", "Sales")
    );
    let long = "x".repeat(101);
    assert!(is_about(
        written(&w, ann, &position(&long, "")).await,
        "title"
    ));
    assert!(is_about(
        written(&w, ann, &position("", &long)).await,
        "department"
    ));
    let nothing = PositionChange::default();
    assert_eq!(written(&w, ann, &nothing).await.unwrap(), kept);
    for broken in ["two\nlines", long.as_str()] {
        let raw = sqlx::query("UPDATE users SET title = $2 WHERE id = $1")
            .bind(ann)
            .bind(broken)
            .execute(&w.db)
            .await;
        assert!(raw.is_err());
    }
}

#[sqlx::test]
async fn people_are_listed_by_department_and_found_by_title(db: PgPool) {
    let w = world(db);
    for (name, title, department) in [
        ("ann", "Head of sales", "Sales"),
        ("bob", "Cook", "Kitchen"),
        ("cid", "Seller", "Sales"),
        ("dan", "", ""),
    ] {
        let id = user(&w, name).await;
        written(&w, id, &position(title, department)).await.unwrap();
    }
    let names = async |filter: UserFilter| {
        let found = w.cloud.users.filtered(&filter, 50, 0).await.unwrap();
        found.into_iter().map(|u| u.username).collect::<Vec<_>>()
    };

    let sales = UserFilter {
        department: Some("Sales".to_owned()),
        ..UserFilter::default()
    };
    let cook = UserFilter {
        search: "cook".to_owned(),
        ..UserFilter::default()
    };

    assert_eq!(names(sales).await, ["ann", "cid"]);
    assert_eq!(names(cook).await, ["bob"]);
    let departments = w.cloud.users.departments().await.unwrap();
    assert_eq!(departments, ["Kitchen", "Sales"]);
}

#[sqlx::test]
async fn a_list_of_people_brings_titles_and_departments(db: PgPool) {
    let w = world(db);
    let long = "x".repeat(101);
    let rows = parse(&format!(
        "username,Job title,Department\nann,Cook,Kitchen\nbob,{long},Kitchen"
    ));

    let made = w.cloud.users.import(&SYSTEM, rows.unwrap(), false, false);
    let made = made.await.unwrap();

    let ann = w.cloud.users.find_by_username("ann").await.unwrap();
    assert_eq!((&*ann.title, &*ann.department), ("Cook", "Kitchen"));
    let problem = &made[1].row.problems[0];
    assert_eq!((problem.field, problem.code), ("title", "too_long"));
    assert!(!made[1].created);
}

#[sqlx::test]
async fn what_single_sign_on_delivers_is_not_written_by_hand(db: PgPool) {
    let w = world(db);
    let p = provider(&w, |f| {
        f.auto_create = true;
        f.claim_title = Some("title".to_owned());
        f.claim_department = Some("department".to_owned());
    })
    .await;
    let mut c = claims("ann", None, false);
    c.title = Told::Text("Head of\nsales".to_owned());

    let ann = signed_in(&w, &p, &c).await;

    assert_eq!(ann.title, "Head of sales");
    assert_eq!((ann.title_from, ann.department_from), (Some(p.id), None));
    let refused = written(&w, ann.id, &position("Boss", "Sales")).await;
    assert!(is_about(refused, "title"));
    let beside = written(&w, ann.id, &position("Head of sales", "Sales")).await;
    assert_eq!(beside.unwrap().department, "Sales");

    c.title = Told::Nothing;
    let ann = signed_in(&w, &p, &c).await;

    assert_eq!((&*ann.title, ann.title_from), ("", None));
    assert_eq!(ann.department, "Sales");
    assert!(written(&w, ann.id, &position("Boss", "")).await.is_ok());
}

#[sqlx::test]
async fn a_provider_that_no_longer_delivers_lets_go(db: PgPool) {
    let w = world(db);
    let named = |f: &mut acloud_core::identity::ProviderForm| {
        f.auto_create = true;
        f.claim_title = Some("title".to_owned());
    };
    let p = provider(&w, named).await;
    let mut c = claims("ann", None, false);
    c.title = Told::Text("Cook".to_owned());
    let held = async || w.cloud.users.find(ann_of(&w).await).await.unwrap();
    signed_in(&w, &p, &c).await;
    assert_eq!(held().await.title_from, Some(p.id));

    let providers = &w.cloud.identity.providers;
    let mut change = form("main");
    named(&mut change);
    providers
        .update(p.id, &change, SecretChange::Keep)
        .await
        .unwrap();
    assert_eq!(held().await.title_from, Some(p.id));
    change.claim_title = None;
    providers
        .update(p.id, &change, SecretChange::Keep)
        .await
        .unwrap();

    let ann = held().await;
    assert_eq!((&*ann.title, ann.title_from), ("Cook", None));

    signed_in(&w, &p, &c).await;
    providers.delete(p.id).await.unwrap();
    assert_eq!(held().await.title_from, None);
}

async fn ann_of(w: &World) -> i64 {
    w.cloud.users.find_by_username("ann").await.unwrap().id
}

#[sqlx::test]
async fn unlinking_lets_go_of_what_was_delivered(db: PgPool) {
    let w = world(db);
    let p = provider(&w, |f| f.claim_title = Some("title".to_owned())).await;
    let ann = user(&w, "ann").await;
    let mut c = claims("ann-sub", None, false);
    c.title = Told::Text("Cook".to_owned());
    let linked = resolve(&w, &p, &c, Some(ann)).await;
    assert!(matches!(linked, Resolution::SignedIn { .. }));
    let links = &w.cloud.identity.links;
    let identity = links.list(ann).await.unwrap().remove(0);
    assert!(is_about(
        written(&w, ann, &position("Boss", "")).await,
        "title"
    ));

    links.unlink(ann, identity.id).await.unwrap();

    assert!(written(&w, ann, &position("Boss", "")).await.is_ok());
}

#[sqlx::test]
async fn people_change_their_own_only_where_the_administrator_lets_them(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let change = position("Cook", "Kitchen");

    let client = Client {
        address: "198.51.100.7".to_owned(),
        agent: "a browser".to_owned(),
    };
    let herself = By::Person(Ctx::person(ann, &w.cloud.iam), client);

    let refused = set_own(&w.db, &herself, ann, &change).await;

    assert!(matches!(refused, Err(Error::Forbidden)));
    sqlx::query("INSERT INTO settings (key, value) VALUES ('instance.own_position', 'true')")
        .execute(&w.db)
        .await
        .unwrap();
    for _ in 0..2 {
        set_own(&w.db, &herself, ann, &change).await.unwrap();
    }
    assert_eq!(w.cloud.users.find(ann).await.unwrap().title, "Cook");
    let filter = Filter {
        action: Some("person.position".to_owned()),
        ..Filter::default()
    };
    let mut c = w.db.acquire().await.unwrap();
    let rows = search(&mut c, &filter, &Ask::first(5)).await.unwrap().items;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].actor_id, &*rows[0].ip),
        (Some(ann), "198.51.100.7")
    );
    assert_eq!(rows[0].details["titleBefore"], "");
    assert!(!rows[0].details.contains_key("app"));
}

#[sqlx::test]
async fn a_name_never_turns_the_text_around_it(db: PgPool) {
    let w = world(db);
    let turned = "\u{202e}Ann\u{2066} Lee";
    let ann = user(&w, "ann").await;
    let shown = async || w.cloud.users.find(ann).await.unwrap().display_name;

    w.cloud
        .profiles
        .set_identity(ann, turned, None)
        .await
        .unwrap();
    assert_eq!(shown().await, "Ann Lee");

    let change = UserUpdate {
        display_name: "Ann\u{202e} Smith".to_owned(),
        email: None,
        is_admin: true,
        is_disabled: false,
        quota_bytes: None,
    };
    let by = By::System("test");
    w.cloud.users.update(&by, ann, &change).await.unwrap();
    assert_eq!(shown().await, "Ann Smith");

    let p = provider(&w, |f| f.auto_create = true).await;
    let mut c = claims("bob-sub", None, false);
    c.display_name = Some("\u{202e}Bob".to_owned());
    assert_eq!(signed_in(&w, &p, &c).await.display_name, "Bob");
    c.display_name = Some("Bob\u{2067} Ray".to_owned());
    assert_eq!(signed_in(&w, &p, &c).await.display_name, "Bob Ray");
}
