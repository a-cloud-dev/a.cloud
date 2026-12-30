use std::collections::BTreeMap;

use acloud_core::iam::{Condition, Effect, Principal as Subject, RuleFields};
use acloud_core::testing::plugin_store as store;
use acloud_core::users::UserUpdate;
use acloud_platform::Host;
use acloud_rights::resources::{Grantee, Member, Resource};
use acloud_rights::{Call as Invocation, Principal};

use crate::guest::guest;
use crate::harness::{Env, NOTES, SCOPE, user};

const ACTIONS: [&str; 4] = ["share", "read", "write", "delete"];
const RESOURCES: u64 = 48;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % sides
    }

    fn actions(&mut self) -> Vec<String> {
        let mask = 1 + self.roll(15);
        ACTIONS
            .iter()
            .enumerate()
            .filter(|(bit, action)| **action == "read" || mask & (1 << bit) != 0)
            .map(|(_, action)| (*action).to_owned())
            .collect()
    }
}

pub(crate) struct World {
    pub(crate) env: Env,
    pub(crate) people: Vec<i64>,
    groups: Vec<i64>,
}

pub fn acting(env: &Env, user: i64, tenant: &str) -> Invocation {
    Invocation {
        scope: SCOPE.to_owned(),
        generation: env.generation,
        tenant: tenant.to_owned(),
        plugin: NOTES.to_owned(),
        digest: blake3::hash(guest()).to_hex().to_string(),
        principal: Principal::User(user),
        agent_key: None,
        is_unattended: false,
    }
}

pub(crate) fn sees(may: &[String]) -> bool {
    may.iter().any(|held| held == "read")
}

fn name(number: u64) -> String {
    format!("p{number:03}")
}

fn page_resource(id: &str) -> Resource {
    Resource {
        owner: NOTES.to_owned(),
        kind: "page".to_owned(),
        id: id.to_owned(),
    }
}

impl World {
    async fn new() -> Self {
        let env = Env::new().await;
        let carol = user(&env.cloud, "carol", "Carol", false).await;
        let dave = user(&env.cloud, "dave", "Dave", false).await;
        let people = vec![env.ada, env.bob, carol, dave];
        let mut groups = Vec::new();
        for (label, members) in [("red", [env.bob, carol]), ("blue", [carol, dave])] {
            let group = acloud_core::testing::groups::create(&env.cloud, label)
                .await
                .unwrap();
            acloud_core::testing::groups::set_members(&env.cloud, group.id, &members)
                .await
                .unwrap();
            groups.push(group.id);
        }
        Self {
            env,
            people,
            groups,
        }
    }

    pub(crate) fn capabilities(&self) -> &Host {
        &self.env.capabilities
    }

    fn person(&self, dice: &mut Dice) -> i64 {
        self.people[dice.roll(4) as usize]
    }

    fn grantee(&self, dice: &mut Dice) -> Grantee {
        match dice.roll(3) {
            0 => Grantee::Group(self.groups[dice.roll(2) as usize]),
            _ => Grantee::User(self.person(dice)),
        }
    }

    async fn resource(&self, number: u64, dice: &mut Dice) {
        let creator = self.person(dice);
        let by = acting(&self.env, creator, "main");
        let id = name(number);
        let capabilities = self.capabilities();
        if dice.roll(2) == 0 {
            capabilities
                .resources
                .register(&by, "page", &id)
                .await
                .unwrap();
            let (to, actions) = (self.grantee(dice), dice.actions());
            capabilities
                .resources
                .share(&by, "page", &id, to, &actions)
                .await
                .unwrap();
            return;
        }
        let manager = Member {
            grantee: Grantee::User(creator),
            actions: vec!["share".to_owned(), "read".to_owned()],
        };
        let other = Member {
            grantee: Grantee::Group(self.groups[dice.roll(2) as usize]),
            actions: dice.actions(),
        };
        capabilities
            .resources
            .register_shared(&by, "page", &id, &[manager, other])
            .await
            .unwrap();
    }

    async fn rule(&self, dice: &mut Dice, scope: Option<&str>) {
        let principal = match dice.roll(3) {
            0 => Subject::Group(self.groups[dice.roll(2) as usize]),
            _ => Subject::User(self.person(dice)),
        };
        let scope = match scope {
            Some(id) => Some(self.number(id).await),
            None => None,
        };
        let action = ACTIONS[dice.roll(4) as usize];
        let fields = RuleFields {
            name: "keep out".into(),
            description: String::new(),
            effect: Effect::Deny,
            actions: vec![format!("plugin:{NOTES}:page:{action}")],
            principal: Some(principal),
            scope,
            condition: Condition::Always,
            enabled: true,
        };
        let iam = &self.env.cloud.iam;
        iam.create_rule(&self.env.cloud.by(self.env.ada), &fields)
            .await
            .unwrap();
    }

    async fn number(&self, id: &str) -> acloud_core::iam::Resource {
        let number = store::resource_number(&self.env.cloud.db, "main", NOTES, id)
            .await
            .unwrap();
        acloud_core::iam::Resource {
            kind: acloud_core::iam::Kind::Plugin,
            id: number,
        }
    }

    pub(crate) async fn checked(&self, user: i64) -> BTreeMap<String, Vec<String>> {
        let by = acting(&self.env, user, "main");
        let mut found = BTreeMap::new();
        for number in 0..RESOURCES {
            let id = name(number);
            let resource = page_resource(&id);
            let mut may = Vec::new();
            for action in ACTIONS {
                let holds = self
                    .capabilities()
                    .resources
                    .check(&by, &resource, action)
                    .await;
                if holds.unwrap() {
                    may.push(action.to_owned());
                }
            }
            found.insert(id, may);
        }
        found
    }

    async fn listed(&self, user: i64, action: &str) -> BTreeMap<String, Vec<String>> {
        let by = acting(&self.env, user, "main");
        let mut found = BTreeMap::new();
        let mut after: Option<String> = None;
        loop {
            let page = self
                .capabilities()
                .resources
                .accessible(&by, "page", action, after.as_deref(), 7)
                .await
                .unwrap();
            assert!(page.resources.len() <= 7);
            for resource in page.resources {
                assert!(found.insert(resource.id, resource.actions).is_none());
            }
            after = page.next;
            if after.is_none() {
                return found;
            }
        }
    }
}

pub(crate) async fn generated() -> World {
    let world = World::new().await;
    let mut dice = Dice(0x5eed);
    for number in 0..RESOURCES {
        world.resource(number, &mut dice).await;
    }
    for _ in 0..3 {
        world.rule(&mut dice, None).await;
    }
    for _ in 0..30 {
        let id = name(dice.roll(RESOURCES));
        world.rule(&mut dice, Some(&id)).await;
    }
    world
}

#[tokio::test(flavor = "multi_thread")]
async fn a_list_holds_exactly_what_a_check_allows() {
    let world = generated().await;
    let mut listed_at_all = 0;
    for user in world.people.clone() {
        let checked = world.checked(user).await;
        for action in ACTIONS {
            let expected: BTreeMap<_, _> = checked
                .iter()
                .filter(|(_, may)| sees(may) && may.iter().any(|held| held == action))
                .map(|(id, may)| (id.clone(), may.clone()))
                .collect();
            let listed = world.listed(user, action).await;
            listed_at_all += listed.len();
            assert_eq!(listed, expected, "user {user} action {action}");
        }
    }
    assert!(listed_at_all > 50, "the generated mix allows too little");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_about_others_answers_like_their_own_check() {
    let world = generated().await;
    let people: Vec<String> = world.people.iter().map(i64::to_string).collect();
    let mut checked = Vec::new();
    for user in &world.people {
        checked.push((*user, world.checked(*user).await));
    }
    let mut answered = 0;
    for (caller, own) in &checked {
        let by = acting(&world.env, *caller, "main");
        for (id, may) in own {
            let answer = world
                .capabilities()
                .resources
                .allowed(&by, "page", id, "read", &people)
                .await;
            if !sees(may) {
                assert!(answer.is_err(), "{caller} {id}");
                continue;
            }
            let expected: Vec<String> = checked
                .iter()
                .filter(|(_, theirs)| theirs[id].iter().any(|held| held == "read"))
                .map(|(user, _)| user.to_string())
                .collect();
            assert_eq!(answer.unwrap(), expected, "{caller} {id}");
            answered += 1;
        }
    }
    assert!(answered > 20, "the generated mix answers too little");
}

#[tokio::test(flavor = "multi_thread")]
async fn lists_and_questions_stay_inside_their_limits() {
    let env = Env::new().await;
    env.notes(&[&["register", "page", "mine"]]).await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let many = vec![bob.clone(); 101];
    let by = acting(&env, env.ada, "main");
    let capabilities = &env.capabilities;

    let empty = capabilities
        .resources
        .accessible(&by, "page", "read", None, 0)
        .await;
    let huge = capabilities
        .resources
        .accessible(&by, "page", "read", None, 1001)
        .await;
    let undeclared = capabilities
        .resources
        .accessible(&by, "page", "erase", None, 1)
        .await;
    let crowd = capabilities
        .resources
        .allowed(&by, "page", "mine", "read", &many)
        .await;

    assert!(empty.is_err() && huge.is_err() && undeclared.is_err() && crowd.is_err());
    let elsewhere = acting(&env, env.ada, "beta");
    let other = capabilities
        .resources
        .accessible(&elsewhere, "page", "read", None, 10)
        .await
        .unwrap();
    assert!(other.resources.is_empty());
    let update = UserUpdate {
        display_name: "Bob".into(),
        email: None,
        is_admin: false,
        is_disabled: true,
        quota_bytes: None,
    };
    env.cloud
        .users
        .update(&acloud_core::iam::By::System("test"), env.bob, &update)
        .await
        .unwrap();
    env.notes(&[&["grant", "page", "mine", &ada, "read"]]).await;
    let answer = capabilities
        .resources
        .allowed(&by, "page", "mine", "read", &[bob, ada.clone(), "x".into()])
        .await
        .unwrap();
    assert_eq!(answer, [ada]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_lists_and_asks_and_a_stranger_learns_nothing() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let lines = env
        .notes(&[
            &["register", "page", "a"],
            &["register", "page", "b"],
            &["accessible", "page", "read", "", "1"],
            &["accessible", "page", "read", "a", "1"],
            &["allowed", "page", "a", "read", &ada, &bob],
        ])
        .await;
    assert_eq!(
        lines[2..],
        [
            "ok:a=share,read,write,delete|a",
            "ok:b=share,read,write,delete|",
            format!("ok:{ada}").as_str(),
        ]
    );

    let stranger = env
        .run(
            NOTES,
            env.bob,
            "main",
            &[
                &["accessible", "page", "read", "", "10"],
                &["allowed", "page", "a", "read", &ada],
                &["allowed", "page", "nothing", "read", &ada],
            ],
        )
        .await;

    assert_eq!(stranger, ["ok:|", "err:not-found:", "err:not-found:"]);
}
