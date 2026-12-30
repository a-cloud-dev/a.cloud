use acloud_core::servers::Line;
use acloud_core::testing::aging::{age_servers, steady_for};
use sqlx::PgPool;

use crate::common::*;

fn line(store: &str) -> Line {
    Line {
        version: "0.8.5".to_owned(),
        zone: None,
        store: store.to_owned(),
        connections: 32,
    }
}

#[sqlx::test]
async fn servers_know_of_each_other_until_they_leave_or_fall_silent(db: PgPool) {
    let (one, two) = (world(db.clone()), world(db.clone()));
    let (one, two) = (&one.cloud.servers, &two.cloud.servers);
    assert_eq!(one.join(line("s3:all/")).await.unwrap().servers, 1);
    assert_eq!(two.join(line("s3:all/")).await.unwrap().servers, 2);
    assert_eq!((one.stay().await.unwrap(), one.living()), (2, 2));

    age_servers(&db, 16).await.unwrap();
    assert_eq!(one.stay().await.unwrap(), 1);
    assert_eq!(two.stay().await.unwrap(), 2);

    age_servers(&db, 41).await.unwrap();
    one.stay().await.unwrap();
    assert!(
        one.gone().await.unwrap().is_empty(),
        "the database was away for all"
    );
    steady_for(&db, &one.name(), 16).await.unwrap();
    assert_eq!(one.gone().await.unwrap(), [two.name()]);
    two.stay().await.unwrap();
    assert!(one.gone().await.unwrap().is_empty());

    two.leave().await.unwrap();
    assert_eq!(two.stay().await.unwrap(), 2, "who left does not come back");
    assert_eq!(one.stay().await.unwrap(), 1);
}
