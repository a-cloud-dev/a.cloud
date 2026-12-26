use acloud_core::identity::Resolution;
use acloud_core::users::{NewUser, UserUpdate};
use sqlx::PgPool;

use crate::common::{World, user, world};
use crate::sso::{claims, provider, resolve};

const COLLEAGUE: &str = "carol@example.org";
const PASSWORD: &str = "correct horse battery";

async fn claimer(world: &World) -> i64 {
    let id = user(world, "mallory").await;
    world
        .cloud
        .profiles
        .set_identity(id, "Mallory", Some(COLLEAGUE))
        .await
        .unwrap();
    id
}

fn carol() -> NewUser {
    NewUser {
        username: "carol".to_owned(),
        display_name: "Carol".to_owned(),
        email: Some(COLLEAGUE.to_owned()),
        password: PASSWORD.to_owned(),
        is_admin: false,
        quota_bytes: None,
    }
}

#[sqlx::test]
async fn a_claimed_address_does_not_catch_the_first_sign_in_of_its_owner(db: PgPool) {
    let world = world(db);
    let mallory = claimer(&world).await;
    let provider = provider(&world, |form| {
        form.link_by_verified_email = true;
        form.auto_create = true;
    })
    .await;

    let found = resolve(
        &world,
        &provider,
        &claims("carol", Some(COLLEAGUE), true),
        None,
    )
    .await;

    let Resolution::SignedIn { user, created, .. } = found else {
        panic!("not signed in: {found:?}");
    };
    assert_ne!(user.id, mallory);
    assert!(created);
}

#[sqlx::test]
async fn a_claimed_address_signs_nobody_in(db: PgPool) {
    let world = world(db);
    claimer(&world).await;

    let outcome = world.cloud.users.verify_password(COLLEAGUE, PASSWORD).await;

    assert!(outcome.is_err());
}

async fn is_confirmed(world: &World, id: i64) -> bool {
    world.cloud.users.find(id).await.unwrap().email_confirmed
}

#[sqlx::test]
async fn only_an_administrator_makes_a_self_set_address_count_and_a_change_withdraws_it(
    db: PgPool,
) {
    let world = world(db);
    let mallory = claimer(&world).await;
    assert!(!is_confirmed(&world, mallory).await);
    assert!(
        world
            .cloud
            .users
            .list(COLLEAGUE, 10, 0)
            .await
            .unwrap()
            .is_empty()
    );

    world
        .cloud
        .users
        .confirm_email(&acloud_core::iam::By::System("test"), mallory)
        .await
        .unwrap();
    assert!(is_confirmed(&world, mallory).await);
    assert!(
        world
            .cloud
            .users
            .verify_password(COLLEAGUE, PASSWORD)
            .await
            .is_ok()
    );

    let profiles = &world.cloud.profiles;
    profiles
        .set_identity(mallory, "M", Some("Carol@Example.org"))
        .await
        .unwrap();
    assert!(is_confirmed(&world, mallory).await);
    profiles
        .set_identity(mallory, "M", Some("other@example.org"))
        .await
        .unwrap();
    assert!(!is_confirmed(&world, mallory).await);
}

#[sqlx::test]
async fn two_accounts_may_name_one_address_but_only_one_is_confirmed(db: PgPool) {
    let world = world(db);
    let mallory = claimer(&world).await;
    let carol = world
        .cloud
        .users
        .create(&acloud_core::iam::By::System("test"), carol())
        .await
        .unwrap();

    assert!(carol.email_confirmed);
    assert!(
        world
            .cloud
            .users
            .confirm_email(&acloud_core::iam::By::System("test"), mallory)
            .await
            .is_err()
    );
    assert!(!is_confirmed(&world, mallory).await);
}

#[sqlx::test]
async fn editing_the_rest_of_an_account_confirms_nothing(db: PgPool) {
    let world = world(db);
    let mallory = claimer(&world).await;
    let admin = NewUser {
        is_admin: true,
        email: None,
        ..carol()
    };
    world
        .cloud
        .users
        .create(&acloud_core::iam::By::System("test"), admin)
        .await
        .unwrap();
    let mut update = UserUpdate {
        display_name: "Still Mallory".to_owned(),
        email: Some(COLLEAGUE.to_owned()),
        is_admin: false,
        is_disabled: false,
        quota_bytes: None,
    };

    let kept = world
        .cloud
        .users
        .update(&acloud_core::iam::By::System("test"), mallory, &update)
        .await
        .unwrap();
    assert!(!kept.email_confirmed);

    update.email = Some("mallory@example.org".to_owned());
    let changed = world
        .cloud
        .users
        .update(&acloud_core::iam::By::System("test"), mallory, &update)
        .await
        .unwrap();
    assert!(changed.email_confirmed);
}

#[sqlx::test]
async fn a_verified_sign_in_confirms_the_address_it_vouches_for(db: PgPool) {
    let world = world(db);
    let mallory = claimer(&world).await;
    let provider = provider(&world, |_| {}).await;

    resolve(
        &world,
        &provider,
        &claims("m", Some(COLLEAGUE), false),
        Some(mallory),
    )
    .await;
    assert!(!is_confirmed(&world, mallory).await);

    resolve(
        &world,
        &provider,
        &claims("m", Some(COLLEAGUE), true),
        Some(mallory),
    )
    .await;
    assert!(is_confirmed(&world, mallory).await);
}
