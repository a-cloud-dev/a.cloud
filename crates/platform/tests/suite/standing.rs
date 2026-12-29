use acloud_core::iam::By;
use acloud_core::users::deletion::Fate;

use crate::farewells::{Leaving, RETENTION_DAYS};
use crate::harness::{NOTES, SCOPE, user};
use crate::work::disable;

#[tokio::test(flavor = "multi_thread")]
async fn a_job_learns_whether_a_person_is_here_away_or_gone_and_nothing_is_guessed() {
    let world = Leaving::new().await;
    let env = &world.env;
    let to_all: &[&str] = &["grant", "page", "lent", "everyone", "read"];
    let made = env.run(NOTES, env.bob, SCOPE, &[to_all]).await;
    assert!(made[0].starts_with("ok:"), "{made:?}");
    let team = env.cloud.teams.create("Plans", None).await.unwrap();
    disable(env, world.carol).await;
    env.cloud
        .users
        .remove(&By::System("test"), world.dave, Fate::Keep, RETENTION_DAYS)
        .await
        .unwrap();
    world.remove(Fate::Keep).await;
    let account = team.account_id.to_string();
    let stranger = user(&env.cloud, "erin", "Erin", false).await;
    let ids =
        [env.ada, world.carol, world.dave, env.bob, 987_654, stranger].map(|id| id.to_string());
    let mut step = vec!["standing"];
    step.extend(ids.iter().map(String::as_str));
    step.extend([account.as_str(), "nonsense"]);

    let said = world.notes(&step).await;

    assert_eq!(
        said,
        "ok:active,away,unknown,gone,unknown,unknown,unknown,unknown"
    );
    assert_eq!(env.as_user(env.ada, &step).await, "err:denied:");
    let many = vec!["1"; 300];
    let too_many = [&["standing"], many.as_slice()].concat();
    assert!(world.notes(&too_many).await.starts_with("err:limit:"));
}
