use acloud_core::iam::{self, By, Condition, Effect, RuleFields};
use acloud_core::testing::leaving::hand_all_but_arrive;
use acloud_core::testing::{committed, groups};
use acloud_core::users::deletion::Fate;
use acloud_files::Permissions;
use acloud_people::agents::{AgentApp, NewAgentToken};
use acloud_platform::{Asking, CallBlobs, ReadingState};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};

use crate::drive::{background, by, file, folder, root, share};
use crate::harness::{Env, KINDS, NOTES, SCOPE};

const PDF: &str = "application/pdf";

fn asks() -> Vec<String> {
    KINDS.map(str::to_owned).to_vec()
}

fn of(env: &Env, person: i64) -> Invocation {
    Invocation {
        principal: Principal::User(person),
        ..background(env)
    }
}

async fn allow(env: &Env, person: i64, with_shared: bool) -> u64 {
    env.capabilities
        .gifts
        .allow_reading(by(person), &Default::default(), asks(), with_shared)
        .await
        .unwrap()
}

async fn own(env: &Env, person: i64, name: &str) -> i64 {
    let home = root(env, person).await;
    file(env, person, home, name, name).await
}

fn pdfs() -> Asking<'static> {
    Asking {
        kind: PDF,
        after: None,
        limit: 500,
        is_newest_first: false,
    }
}

async fn listed(env: &Env, person: i64) -> Vec<i64> {
    let page = env
        .capabilities
        .drive
        .mine(&of(env, person), None, pdfs())
        .await
        .unwrap();
    page.entries.iter().map(|entry| entry.id).collect()
}

async fn read(env: &Env, by: &Invocation, node: i64) -> Result<bool, CapabilityError> {
    let found = env.capabilities.drive.entry(by, &node.to_string()).await;
    match found {
        Ok(entry) => Ok(entry.writable),
        Err(error) => Err(error),
    }
}

async fn is_readable(env: &Env, person: i64, node: i64) -> bool {
    read(env, &of(env, person), node).await.is_ok()
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_read_before_the_person_agrees() {
    let env = Env::new().await;
    let mine = own(&env, env.ada, "a.pdf").await;

    assert!(!is_readable(&env, env.ada, mine).await);
    let refused = env
        .capabilities
        .drive
        .mine(&of(&env, env.ada), None, pdfs())
        .await;
    assert!(matches!(refused, Err(CapabilityError::Denied)));

    allow(&env, env.ada, false).await;

    assert_eq!(read(&env, &of(&env, env.ada), mine).await.ok(), Some(false));
    assert_eq!(listed(&env, env.ada).await, [mine]);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_own_files_of_the_kind_and_no_folder() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let holder = folder(&env, env.ada, home, "scans.pdf").await;
    let inside = file(&env, env.ada, holder, "deep.pdf", "x").await;
    let text = own(&env, env.ada, "a.txt").await;
    let photo = own(&env, env.ada, "p.jpg").await;
    let theirs = own(&env, env.bob, "b.pdf").await;
    allow(&env, env.ada, false).await;

    assert_eq!(listed(&env, env.ada).await, [inside]);
    assert!(is_readable(&env, env.ada, photo).await);
    for node in [text, holder, theirs, home] {
        assert!(!is_readable(&env, env.ada, node).await, "{node}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn shared_files_count_only_when_the_person_said_so_and_only_while_shared() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let shared = folder(&env, env.ada, home, "shared").await;
    let node = file(&env, env.ada, shared, "plan.pdf", "plan").await;
    let share_id = share(&env, shared, Permissions::READ).await;
    allow(&env, env.bob, false).await;
    assert!(!is_readable(&env, env.bob, node).await);
    assert!(listed(&env, env.bob).await.is_empty());

    allow(&env, env.bob, true).await;
    assert!(is_readable(&env, env.bob, node).await);
    assert_eq!(listed(&env, env.bob).await, [node]);

    env.cloud.shares().delete(env.ada, share_id).await.unwrap();
    assert!(!is_readable(&env, env.bob, node).await);
    assert!(listed(&env, env.bob).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn files_on_their_way_to_the_person_count_only_where_they_were_shared_before() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let shared = folder(&env, env.ada, home, "shared").await;
    let given = file(&env, env.ada, shared, "plan.pdf", "plan").await;
    let hidden = own(&env, env.ada, "hidden.pdf").await;
    share(&env, shared, Permissions::READ).await;
    allow(&env, env.bob, true).await;
    env.cloud.users.set_admin(env.bob, true).await.unwrap();
    let (users, to_bob) = (&env.cloud.users, Fate::ToUser(env.bob));
    let begun = users.begin_hand_over(&By::System("test"), env.ada, to_bob);
    begun.await.unwrap();
    hand_all_but_arrive(&env.cloud, env.ada).await.unwrap();

    assert_eq!(listed(&env, env.bob).await, [given]);
    assert!(is_readable(&env, env.bob, given).await);
    assert!(!is_readable(&env, env.bob, hidden).await);

    allow(&env, env.bob, false).await;
    assert!(listed(&env, env.bob).await.is_empty());
    assert!(!is_readable(&env, env.bob, given).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_in_the_bin_is_not_read() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let shelf = folder(&env, env.ada, home, "shelf").await;
    let node = file(&env, env.ada, shelf, "old.pdf", "old").await;
    allow(&env, env.ada, false).await;
    assert!(is_readable(&env, env.ada, node).await);

    env.cloud.files().trash(env.ada, shelf).await.unwrap();

    assert!(!is_readable(&env, env.ada, node).await);
    assert!(listed(&env, env.ada).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_job_names_the_person_and_an_answer_for_one_never_reads_the_others() {
    let env = Env::new().await;
    let mine = own(&env, env.ada, "a.pdf").await;
    let theirs = own(&env, env.bob, "b.pdf").await;
    allow(&env, env.ada, false).await;
    allow(&env, env.bob, false).await;
    let drive = &env.capabilities.drive;
    let ada = env.ada.to_string();
    let mut call = CallBlobs::default();

    assert!(read(&env, &background(&env), mine).await.is_err());
    let opened = drive
        .open_for(&background(&env), &ada, &mine.to_string(), &mut call)
        .await;
    assert!(opened.is_ok());
    let crossed = drive
        .open_for(&background(&env), &ada, &theirs.to_string(), &mut call)
        .await;
    assert!(matches!(crossed, Err(CapabilityError::NotFound)));
    let named = drive
        .open_for(&of(&env, env.bob), &ada, &mine.to_string(), &mut call)
        .await;
    assert!(matches!(named, Err(CapabilityError::Denied)));
    assert!(!is_readable(&env, env.ada, theirs).await);

    let (readers, next) = drive.readers(&background(&env), None, 10).await.unwrap();
    let people: Vec<i64> = readers.iter().map(|one| one.person_id).collect();
    assert_eq!((people, next), (vec![env.ada, env.bob], None));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_never_reads_by_the_grant() {
    let env = Env::new().await;
    let mine = own(&env, env.ada, "a.pdf").await;
    allow(&env, env.ada, false).await;
    let agent = Invocation {
        agent_key: Some(1),
        ..of(&env, env.ada)
    };

    assert!(matches!(
        read(&env, &agent, mine).await,
        Err(CapabilityError::NotFound)
    ));
    let listed = env.capabilities.drive.mine(&agent, None, pdfs()).await;
    assert!(matches!(listed, Err(CapabilityError::Denied)));
}

#[tokio::test(flavor = "multi_thread")]
async fn taken_back_or_no_longer_permitted_reading_ends_at_once() {
    let env = Env::new().await;
    let mine = own(&env, env.ada, "a.pdf").await;
    let photo = own(&env, env.ada, "p.jpg").await;
    allow(&env, env.ada, false).await;
    let gifts = &env.capabilities.gifts;

    gifts
        .take_reading_back(by(env.ada), &Default::default())
        .await
        .unwrap();
    assert!(!is_readable(&env, env.ada, mine).await);

    allow(&env, env.ada, false).await;
    let permitted = acloud_apps::ComponentGrant {
        plugin: NOTES,
        capability: "read-all",
        resource: Some(PDF),
    };
    committed(&env.cloud, async |tx| {
        let taken = acloud_apps::Change::Revoke(permitted);
        acloud_apps::permit(tx, SCOPE, taken, &acloud_core::iam::By::System("test")).await
    })
    .await
    .unwrap();
    assert!(!is_readable(&env, env.ada, mine).await);
    assert!(is_readable(&env, env.ada, photo).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_is_remembered_and_agreeing_needs_the_kinds_that_were_shown() {
    let env = Env::new().await;
    let gifts = &env.capabilities.gifts;

    gifts
        .refuse_reading(by(env.ada), &Default::default())
        .await
        .unwrap();
    let refused = gifts.reading_of(by(env.ada)).await.unwrap();
    assert_eq!(refused.state, ReadingState::Refused);

    let other = gifts
        .allow_reading(by(env.ada), &Default::default(), vec![PDF.into()], false)
        .await;
    assert!(matches!(other, Err(CapabilityError::Conflict(_))));

    allow(&env, env.ada, false).await;
    gifts
        .refuse_reading(by(env.ada), &Default::default())
        .await
        .unwrap();
    let given = gifts.reading_of(by(env.ada)).await.unwrap();
    assert_eq!((given.state, given.kinds), (ReadingState::Given, asks()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_that_denies_reading_ends_it() {
    let env = Env::new().await;
    let mine = own(&env, env.ada, "a.pdf").await;
    allow(&env, env.ada, false).await;
    let fields = RuleFields {
        name: "keep out".into(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: Some(iam::Principal::User(env.ada)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };
    let by_admin = env.cloud.by(env.ada);

    env.cloud.iam.create_rule(&by_admin, &fields).await.unwrap();

    assert!(!is_readable(&env, env.ada, mine).await);
    assert!(listed(&env, env.ada).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn team_folders_count_as_shared() {
    let env = Env::new().await;
    let group = groups::create(&env.cloud, "readers").await.unwrap();
    groups::set_members(&env.cloud, group.id, &[env.bob])
        .await
        .unwrap();
    let team = env.cloud.teams.create("Archive", None).await.unwrap();
    let team = env
        .cloud
        .teams
        .set_group(team.id, group.id, Permissions::ALL)
        .await
        .unwrap();
    let node = file(&env, env.bob, team.node_id, "contract.pdf", "c").await;

    allow(&env, env.bob, false).await;
    assert!(!is_readable(&env, env.bob, node).await);
    allow(&env, env.bob, true).await;
    assert_eq!(listed(&env, env.bob).await, [node]);
    assert!(is_readable(&env, env.bob, node).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn agreeing_takes_the_app_out_of_the_persons_agent_keys() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let key = NewAgentToken {
        name: "helper".into(),
        scopes: 1,
        folder_ids: vec![home],
        days: 30,
        apps: vec![AgentApp {
            plugin: NOTES.into(),
            may_write: false,
        }],
    };
    let (key, _) = env.cloud.agents.issue(env.ada, key).await.unwrap();

    assert_eq!(allow(&env, env.ada, false).await, 1);

    let left = env.cloud.agents.chosen_apps(key.id).await.unwrap();
    assert!(left.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn newest_first_goes_down_the_pages_without_a_gap() {
    let env = Env::new().await;
    let mut made = Vec::new();
    for name in ["a.pdf", "b.pdf", "c.pdf"] {
        made.push(own(&env, env.ada, name).await);
    }
    allow(&env, env.ada, false).await;
    let mut after: Option<String> = None;
    let mut seen = Vec::new();

    loop {
        let asking = Asking {
            limit: 2,
            after: after.as_deref(),
            is_newest_first: true,
            ..pdfs()
        };
        let page = env
            .capabilities
            .drive
            .mine(&of(&env, env.ada), None, asking)
            .await
            .unwrap();
        seen.extend(page.entries.iter().map(|entry| entry.id));
        after = page.next;
        if after.is_none() {
            break;
        }
    }

    made.reverse();
    assert_eq!(seen, made);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_asks_for_its_state_and_its_files() {
    let env = Env::new().await;
    let node = own(&env, env.ada, "a.pdf").await;
    let before = env.as_user(env.ada, &["file-reading"]).await;
    allow(&env, env.ada, false).await;

    let after = env.as_user(env.ada, &["file-reading"]).await;
    let listed = env.as_user(env.ada, &["file-mine", PDF]).await;

    assert_eq!(before, "ok:ReadingState::NotAsked:");
    assert_eq!(after, "ok:ReadingState::Given:application/pdf,image/*");
    assert!(
        listed.starts_with(&format!("ok:file:{node}:a.pdf:")),
        "{listed}"
    );
}
