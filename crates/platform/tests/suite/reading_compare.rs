use std::time::Duration;

use acloud_apps::{Change, ComponentGrant};
use acloud_core::iam::{self, By, Condition, Effect, RuleFields};
use acloud_core::testing::filing::Target;
use acloud_core::testing::history::versions;
use acloud_core::testing::{committed, groups};
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, Terms};

use crate::drive::{file, folder, root};
use crate::harness::{Env, NOTES, SCOPE};
use crate::reading_feed::{allow, changed, compare, since};

async fn compare_at(env: &Env, person: i64) -> i64 {
    sqlx::query_scalar("SELECT compare_at FROM plugin_kind_grants WHERE person_id = $1")
        .bind(person)
        .fetch_one(&env.cloud.db)
        .await
        .unwrap()
}

async fn wanted(env: &Env, person: i64) -> Option<i64> {
    sqlx::query_scalar("SELECT due_at FROM plugin_kind_wanted WHERE person_id = $1")
        .bind(person)
        .fetch_optional(&env.cloud.db)
        .await
        .unwrap()
}

fn denial(person: i64) -> RuleFields {
    RuleFields {
        name: "keep out".into(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: Some(iam::Principal::User(person)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn several_changes_make_one_comparison_for_the_people_they_concern() {
    let env = Env::new().await;
    allow(&env, env.ada, false).await;
    allow(&env, env.bob, false).await;
    let of_ada = wanted(&env, env.ada).await;
    let by_admin = env.cloud.by(env.ada);

    let rule = env.cloud.iam.create_rule(&by_admin, &denial(env.bob)).await;
    rule.unwrap();
    let due = wanted(&env, env.bob).await;
    assert!(due.is_some());
    assert_eq!(wanted(&env, env.ada).await, of_ada);

    let team = groups::create(&env.cloud, "team").await.unwrap();
    groups::set_members(&env.cloud, team.id, &[env.bob])
        .await
        .unwrap();

    assert_eq!(wanted(&env, env.bob).await, due);
    assert_eq!(wanted(&env, env.ada).await, of_ada);
}

#[tokio::test(flavor = "multi_thread")]
async fn no_comparison_runs_beside_another() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let node = file(&env, env.ada, home, "one.pdf", "1").await;
    allow(&env, env.ada, false).await;
    let start = since(&env, env.ada, None).await;
    let by_admin = env.cloud.by(env.ada);
    let rule = env.cloud.iam.create_rule(&by_admin, &denial(env.ada)).await;
    rule.unwrap();
    let mut other = env.cloud.db.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('kind-comparison', 0))")
        .execute(&mut *other)
        .await
        .unwrap();

    compare(&env).await;
    let waiting = since(&env, env.ada, Some(&start.cursor)).await;
    assert!(waiting.gone.is_empty());

    other.rollback().await.unwrap();
    compare(&env).await;
    let after = since(&env, env.ada, Some(&start.cursor)).await;
    assert_eq!(after.gone, [node]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_kind_is_told_at_the_next_turn() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    file(&env, env.ada, home, "one.pdf", "1").await;
    let photo = file(&env, env.ada, home, "p.jpg", "1").await;
    allow(&env, env.ada, false).await;
    let start = since(&env, env.ada, None).await;
    let permitted = ComponentGrant {
        plugin: NOTES,
        capability: "read-all",
        resource: Some("image/*"),
    };
    committed(&env.cloud, async |tx| {
        let taken = Change::Revoke(permitted);
        acloud_apps::permit(tx, SCOPE, taken, &By::System("test")).await
    })
    .await
    .unwrap();

    compare(&env).await;
    let after = since(&env, env.ada, Some(&start.cursor)).await;

    assert_eq!(after.gone, [photo]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_expired_share_is_told_as_gone() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let shared = folder(&env, env.ada, home, "shared").await;
    let node = file(&env, env.ada, shared, "plan.pdf", "plan").await;
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: Some(acloud_base::secret::unix_now() + 3),
        password: None,
    };
    env.cloud
        .shares()
        .create(env.ada, shared, Grantee::Person(env.bob), terms)
        .await
        .unwrap();
    allow(&env, env.bob, true).await;
    let start = since(&env, env.bob, None).await;
    assert_eq!(changed(&start), [node]);

    tokio::time::sleep(Duration::from_secs(4)).await;
    let after = since(&env, env.bob, Some(&start.cursor)).await;

    assert_eq!(after.gone, [node]);
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_for_good_and_restoring_a_version_are_told() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let node = file(&env, env.ada, home, "one.pdf", "first").await;
    file(&env, env.ada, home, "one.pdf", "second").await;
    allow(&env, env.ada, false).await;
    let start = since(&env, env.ada, None).await;
    let older = versions(&env.cloud, env.ada, node).await.unwrap()[0].id;

    let files = env.cloud.files();
    files.restore_version(env.ada, older).await.unwrap();
    let restored = since(&env, env.ada, Some(&start.cursor)).await;
    assert_eq!(changed(&restored), [node]);

    files.trash(env.ada, node).await.unwrap();
    files.purge(env.ada, node).await.unwrap();
    let after = since(&env, env.ada, Some(&restored.cursor)).await;
    assert_eq!((changed(&after), after.gone), (vec![], vec![node]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_of_another_kind_is_gone_and_comes_back() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let node = file(&env, env.ada, home, "one.pdf", "1").await;
    allow(&env, env.ada, false).await;
    let start = since(&env, env.ada, None).await;
    let named = |name: &str| Target {
        parent_id: home,
        name: name.into(),
        is_overwrite: false,
    };
    let files = env.cloud.files();

    files
        .relocate(env.ada, node, named("one.txt"))
        .await
        .unwrap();
    let away = since(&env, env.ada, Some(&start.cursor)).await;
    assert_eq!(away.gone, [node]);

    files
        .relocate(env.ada, node, named("one.pdf"))
        .await
        .unwrap();
    let back = since(&env, env.ada, Some(&away.cursor)).await;
    assert_eq!((changed(&back), back.gone), (vec![node], vec![]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_team_folder_comes_and_goes_with_the_membership() {
    let env = Env::new().await;
    let group = groups::create(&env.cloud, "staff").await.unwrap();
    groups::set_members(&env.cloud, group.id, &[env.ada, env.bob])
        .await
        .unwrap();
    let team = env.cloud.teams.create("Marketing", None).await.unwrap();
    env.cloud
        .teams
        .set_group(team.id, group.id, Permissions::EDITOR)
        .await
        .unwrap();
    let node = file(&env, env.ada, team.node_id, "plan.pdf", "plan").await;
    allow(&env, env.bob, true).await;
    let start = since(&env, env.bob, None).await;
    assert_eq!(changed(&start), [node]);

    groups::set_members(&env.cloud, group.id, &[env.ada])
        .await
        .unwrap();
    let out = since(&env, env.bob, Some(&start.cursor)).await;
    assert_eq!(out.gone, [node]);

    groups::set_members(&env.cloud, group.id, &[env.ada, env.bob])
        .await
        .unwrap();
    let back = since(&env, env.bob, Some(&out.cursor)).await;
    assert_eq!(changed(&back), [node]);
}

#[tokio::test(flavor = "multi_thread")]
async fn memberships_written_again_unchanged_concern_nobody() {
    let env = Env::new().await;
    let team = groups::create(&env.cloud, "team").await.unwrap();
    groups::set_members(&env.cloud, team.id, &[env.ada])
        .await
        .unwrap();
    allow(&env, env.ada, false).await;
    let before = (compare_at(&env, env.ada).await, wanted(&env, env.ada).await);

    groups::set_memberships(&env.cloud, env.ada, &[team.id])
        .await
        .unwrap();

    assert_eq!(
        (compare_at(&env, env.ada).await, wanted(&env, env.ada).await),
        before
    );
}

const HELD: i64 = 4711;
const HOLD_AT_THE_END: &str = "CREATE FUNCTION public.held_comparison() RETURNS trigger
    LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(4711); RETURN NEW; END $$;
    CREATE TRIGGER held_comparison BEFORE UPDATE ON public.plugin_kind_grants FOR EACH ROW
    WHEN (OLD.sweep_after = 0 AND NEW.sweep_after IS NULL)
    EXECUTE FUNCTION public.held_comparison()";
const IS_HELD: &str = "SELECT EXISTS (SELECT 1 FROM pg_locks l
    JOIN pg_database d ON d.oid = l.database AND d.datname = current_database()
    WHERE l.locktype = 'advisory' AND l.objid = 4711 AND NOT l.granted)";

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_changed_while_a_comparison_runs_is_compared_again() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let node = file(&env, env.ada, home, "one.pdf", "1").await;
    allow(&env, env.ada, false).await;
    let start = since(&env, env.ada, None).await;
    sqlx::query("UPDATE plugin_kind_grants SET compare_at = 0")
        .execute(&env.cloud.db)
        .await
        .unwrap();
    sqlx::raw_sql(HOLD_AT_THE_END)
        .execute(&env.cloud.owner)
        .await
        .unwrap();
    let mut holder = env.cloud.db.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(HELD)
        .execute(&mut *holder)
        .await
        .unwrap();

    let meanwhile = async {
        while !sqlx::query_scalar::<_, bool>(IS_HELD)
            .fetch_one(&env.cloud.db)
            .await
            .unwrap()
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let by_admin = env.cloud.by(env.ada);
        let denied = denial(env.ada);
        let rule = env.cloud.iam.create_rule(&by_admin, &denied);
        let made = tokio::time::timeout(Duration::from_secs(10), rule).await;
        made.expect("a rule change waits for no comparison")
            .unwrap();
        holder.rollback().await.unwrap();
    };
    let both = async { tokio::join!(compare(&env), meanwhile) };
    tokio::time::timeout(Duration::from_secs(60), both)
        .await
        .expect("the comparison is paused and goes on");
    compare(&env).await;
    let after = since(&env, env.ada, Some(&start.cursor)).await;

    assert_eq!(after.gone, [node]);
}

const HELD_FEED: &str = "SELECT pg_advisory_xact_lock(hashtextextended(
    'kind-feed:' || tenant || ':' || plugin_id || ':' || person_id, 0))
    FROM plugin_kind_grants WHERE person_id = $1";

#[tokio::test(flavor = "multi_thread")]
async fn a_busy_feed_leaves_the_turn_to_the_next_one() {
    let env = Env::new().await;
    allow(&env, env.ada, false).await;
    allow(&env, env.bob, false).await;
    sqlx::query("UPDATE plugin_kind_grants SET compare_at = 0")
        .execute(&env.cloud.db)
        .await
        .unwrap();
    let mut asking = env.cloud.db.begin().await.unwrap();
    sqlx::query(HELD_FEED)
        .bind(env.ada)
        .execute(&mut *asking)
        .await
        .unwrap();

    compare(&env).await;

    assert_eq!(compare_at(&env, env.ada).await, 0);
    assert!(compare_at(&env, env.bob).await > 0);
}
