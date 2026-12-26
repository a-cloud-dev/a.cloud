use acloud_base::Error;
use acloud_core::users::NewUser;
use sqlx::PgPool;

use crate::common::world;

const ADDRESS: &str = "ben@example.org";
const BENS: &str = "correct horse battery";
const EVES: &str = "another long password";
const CLIENT: &str = "203.0.113.7";

fn account(username: &str, email: Option<&str>, password: &str) -> NewUser {
    NewUser {
        username: username.to_owned(),
        display_name: username.to_owned(),
        email: email.map(str::to_owned),
        password: password.to_owned(),
        is_admin: false,
        quota_bytes: None,
    }
}

#[sqlx::test]
async fn an_address_signs_its_owner_in_and_nobody_who_took_it_as_a_name(db: PgPool) {
    let cloud = world(db).cloud;
    let eve = account(ADDRESS, Some("eve@example.org"), EVES);
    let eve = cloud
        .users
        .create(&acloud_core::iam::By::System("test"), eve)
        .await
        .unwrap()
        .id;
    let ben = account("ben", Some(ADDRESS), BENS);
    let ben = cloud
        .users
        .create(&acloud_core::iam::By::System("test"), ben)
        .await
        .unwrap()
        .id;
    let (_, bens_token) = cloud.tokens.issue(ben, "phone").await.unwrap();
    let (_, eves_token) = cloud.tokens.issue(eve, "phone").await.unwrap();

    let by_password = cloud.users.verify_password(ADDRESS, BENS).await.unwrap();
    let on_the_web = cloud.users.credentials_for_login(ADDRESS).await.unwrap();
    let by_token = cloud.tokens.authenticate(ADDRESS, &bens_token, CLIENT);
    let by_token = by_token.await.unwrap();
    let app_only = cloud
        .tokens
        .authenticate_app_token(ADDRESS, &bens_token, CLIENT);
    let (app_only, _) = app_only.await.unwrap();
    assert_eq!(
        [
            by_password.id,
            on_the_web.unwrap().user.id,
            by_token.id,
            app_only.id
        ],
        [ben; 4]
    );

    let password = cloud.users.verify_password(ADDRESS, EVES).await;
    assert!(matches!(password, Err(Error::Unauthorized)));
    for secret in [EVES, eves_token.as_str()] {
        let refused = cloud.tokens.authenticate(ADDRESS, secret, CLIENT).await;
        assert!(matches!(refused, Err(Error::Unauthorized)));
    }
    let refused = cloud
        .tokens
        .authenticate_app_token(ADDRESS, &eves_token, CLIENT)
        .await;
    assert!(matches!(refused, Err(Error::Unauthorized)));

    let own = cloud
        .users
        .verify_password("eve@example.org", EVES)
        .await
        .unwrap();
    assert_eq!(own.id, eve);
    assert!(cloud.users.verify_password_of(eve, EVES).await.is_ok());
    assert!(cloud.users.verify_password_of(eve, BENS).await.is_err());
}

#[sqlx::test]
async fn nobody_takes_the_confirmed_address_of_somebody_as_a_name(db: PgPool) {
    let cloud = world(db).cloud;
    let ben = account("ben", Some(ADDRESS), BENS);
    cloud
        .users
        .create(&acloud_core::iam::By::System("test"), ben)
        .await
        .unwrap();

    let eve = account("Ben@Example.org", None, EVES);
    let refused = cloud
        .users
        .create(&acloud_core::iam::By::System("test"), eve)
        .await;
    assert!(matches!(refused, Err(Error::AlreadyExists(name)) if name == "Ben@Example.org"));

    let own = account("carol@example.org", Some("carol@example.org"), EVES);
    assert!(
        cloud
            .users
            .create(&acloud_core::iam::By::System("test"), own)
            .await
            .is_ok()
    );
}
