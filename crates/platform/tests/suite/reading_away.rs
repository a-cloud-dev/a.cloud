use acloud_core::iam::By;
use acloud_files::Permissions;
use acloud_platform::{Asking, ReadingState};
use acloud_rights::Error as CapabilityError;

use crate::drive::{background, give, own_file, share};
use crate::harness::Env;
use crate::reading_feed::{allow, changed, since};
use crate::work::disable;

const PDFS: Asking<'static> = Asking {
    kind: "application/pdf",
    after: None,
    limit: 10,
    is_newest_first: false,
};

async fn let_in_again(env: &Env, person: i64) {
    let by = By::System("test");
    env.cloud
        .users
        .set_disabled(&by, person, false)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disabled_person_reads_nothing_and_their_yes_counts_again_afterwards() {
    let env = Env::new().await;
    let file = own_file(&env, env.bob, "agreed.pdf").await;
    allow(&env, env.bob, false).await;
    let drive = &env.capabilities.drive;
    let job = background(&env);
    let bob = env.bob.to_string();
    let before = drive.reading(&job, Some(&bob)).await.unwrap();
    assert_eq!(before.state, ReadingState::Given);

    disable(&env, env.bob).await;
    let away = drive.reading(&job, Some(&bob)).await.unwrap();
    let listed = drive.mine(&job, Some(&bob), PDFS).await;
    let followed = drive.changes(&job, Some(&bob), (None, 10)).await;

    assert_eq!(away.state, ReadingState::NotAsked);
    assert_eq!((away.kinds.len(), away.since), (0, None));
    assert!(matches!(listed, Err(CapabilityError::Denied)));
    assert!(matches!(followed, Err(CapabilityError::Denied)));

    let_in_again(&env, env.bob).await;
    assert_eq!(drive.reading(&job, Some(&bob)).await.unwrap(), before);
    assert_eq!(changed(&since(&env, env.bob, None).await), [file]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_somebody_else_gave_the_app_is_not_read_for_a_disabled_person() {
    let env = Env::new().await;
    let file = own_file(&env, env.ada, "lent.txt").await;
    share(&env, file, Permissions::READ).await;
    give(&env, env.ada, file, false).await.unwrap();
    let drive = &env.capabilities.drive;
    let job = background(&env);
    let bob = env.bob.to_string();
    let asked = [file.to_string()];
    assert_eq!(drive.still(&job, Some(&bob), &asked).await.unwrap(), asked);

    disable(&env, env.bob).await;
    let away = drive.still(&job, Some(&bob), &asked).await.unwrap();

    assert_eq!(away, Vec::<String>::new());
    let_in_again(&env, env.bob).await;
    assert_eq!(drive.still(&job, Some(&bob), &asked).await.unwrap(), asked);
}
