use std::fmt::Debug;
use std::sync::Arc;

use acloud_base::rights::Proof;
use acloud_base::{Db, Error, Result};
use acloud_core::files::Permissions;
use acloud_core::iam::{self, Condition, Effect, Kind, Principal, Resource, RuleFields, catalogue};
use acloud_people::rules as new;
use async_trait::async_trait;
use sqlx::{PgConnection, PgPool};

use crate::kit::*;

const PEOPLE: usize = 5;
const ROUNDS: u64 = 12;
const RULES: u64 = 14;
const BITS: std::ops::Range<i32> = 0..32;
const NODE_BITS: &str = "SELECT CASE WHEN owner_id = $1 THEN 31 ELSE share_bits($1, id, $2) END FROM nodes WHERE id = $3";

struct NodesOnly;

#[async_trait]
impl new::RuleTargets for NodesOnly {
    async fn check(
        &self,
        _: &mut PgConnection,
        _: &[String],
        _: new::Effect,
        _: Option<new::Resource>,
    ) -> Result<new::Ladder> {
        Err(Error::NotFound)
    }

    async fn decide(
        &self,
        _: &mut PgConnection,
        _: i64,
        _: &str,
        _: new::Resource,
    ) -> Result<new::Decision> {
        Err(Error::NotFound)
    }

    async fn choices(&self, _: &mut PgConnection) -> Result<Vec<(new::Resource, String)>> {
        Ok(Vec::new())
    }

    async fn resources_of(&self, _: &mut PgConnection, _: i64) -> Result<Vec<new::Resource>> {
        Ok(Vec::new())
    }

    async fn holding(
        &self,
        _: &mut PgConnection,
        _: i64,
        _: new::Resource,
    ) -> Result<Option<new::Holding>> {
        Ok(None)
    }

    async fn label(&self, c: &mut PgConnection, resource: new::Resource) -> Result<String> {
        sqlx::query_scalar("SELECT name FROM nodes WHERE id = $1")
            .bind(resource.id)
            .fetch_optional(c)
            .await?
            .ok_or(Error::NotFound)
    }

    async fn file_bits(&self, c: &mut PgConnection, user: i64, node: i64) -> Result<i32> {
        let now = acloud_base::secret::unix_now();
        let bits: Option<i32> = sqlx::query_scalar(NODE_BITS)
            .bind(user)
            .bind(now)
            .bind(node)
            .fetch_optional(c)
            .await?;
        Ok(bits.unwrap_or(0))
    }
}

struct Draw(u64);

impl Draw {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }

    fn of<T: Copy>(&mut self, from: &[T]) -> T {
        from[usize::try_from(self.below(from.len() as u64)).expect("index")]
    }
}

struct Scene {
    w: World,
    admin: i64,
    people: Vec<i64>,
    groups: Vec<i64>,
    nodes: Vec<i64>,
}

async fn scene(db: PgPool) -> Scene {
    let w = world(db);
    let admin = site_admin(&w, "root").await;
    let second = site_admin(&w, "rhea").await;
    let mut people = vec![admin, second];
    for number in 0..PEOPLE - 2 {
        people.push(user(&w, &format!("user{number}")).await);
    }
    let mut draw = Draw(0x9e37_79b9);
    let mut groups = Vec::new();
    for number in 0..3 {
        let members: Vec<i64> = people
            .iter()
            .copied()
            .filter(|_| draw.below(2) == 0)
            .collect();
        groups.push(group(&w, &format!("group{number}"), &members).await);
    }
    let mut nodes = Vec::new();
    for owner in &people {
        let held = note(&w, *owner).await;
        nodes.push(held.id);
        let with = draw.of(&people);
        if with != *owner {
            let rights = draw.of(&[Permissions::VIEWER, Permissions::EDITOR, Permissions::ALL]);
            share(&w, *owner, held, with, rights).await;
        }
    }
    Scene {
        w,
        admin,
        people,
        groups,
        nodes,
    }
}

fn rule_of(scene: &Scene, draw: &mut Draw, number: u64) -> RuleFields {
    let ladder = draw.of(&[iam::Ladder::Site, iam::Ladder::Files]);
    let of_ladder: Vec<_> = catalogue::ACTIONS
        .iter()
        .filter(|action| action.ladder == ladder)
        .collect();
    let effect = draw.of(&[Effect::Allow, Effect::Deny]);
    let mut actions: Vec<String> = of_ladder
        .iter()
        .filter(|action| effect == Effect::Deny || action.grantable)
        .filter(|_| draw.below(2) == 0)
        .map(|action| action.id.to_owned())
        .collect();
    if actions.is_empty() {
        actions.push(of_ladder[0].id.to_owned());
    }
    let manages = actions.iter().any(|action| action == catalogue::MANAGE);
    let principal = match draw.below(3) {
        _ if manages => Some(Principal::User(draw.of(&scene.people[2..]))),
        0 => None,
        1 => Some(Principal::User(draw.of(&scene.people))),
        _ => Some(Principal::Group(draw.of(&scene.groups))),
    };
    let roles: Vec<_> = catalogue::roles_of(ladder).map(|role| role.name).collect();
    let condition = if effect == Effect::Deny && draw.below(2) == 0 {
        Condition::RoleBelow(draw.of(&roles).to_owned())
    } else {
        Condition::Always
    };
    RuleFields {
        name: format!("rule {number}"),
        description: String::new(),
        effect,
        actions,
        principal,
        scope: None,
        condition,
        enabled: draw.below(5) != 0,
    }
}

fn same<A: Debug, B: Debug>(old: &A, new: &B, of: &str) {
    assert_eq!(format!("{old:?}"), format!("{new:?}"), "{of}");
}

async fn compare_person(scene: &Scene, fresh: &new::Iam, person: i64, round: u64) {
    let old = &scene.w.cloud.iam;
    let nodes = scene
        .nodes
        .iter()
        .map(|id| (Kind::Node, new::Kind::Node, *id));
    let system = (Kind::System, new::Kind::System, 0);
    let actions = catalogue::ACTIONS.iter().map(|action| action.id);
    for action in actions.chain(["files.node.unknown"]) {
        for (kind, new_kind, id) in nodes.clone().chain([system]) {
            let asked = Resource { kind, id };
            let again = new::Resource { kind: new_kind, id };
            let label = format!("round {round}: {person} {action} {asked:?}");
            let decided = old.decide(person, action, asked).await;
            same(&decided, &fresh.decide(person, action, again).await, &label);
            let required = old.require(person, action, asked).await;
            same(
                &required,
                &fresh.require(person, action, again).await,
                &label,
            );
        }
    }
    let lens = old.file_lens(person).await.expect("lens");
    let fresh_lens = fresh.file_lens(person).await.expect("lens");
    for bits in BITS {
        let label = format!("round {round}: the lens of {person} on {bits}");
        assert_eq!(lens.effective(bits), fresh_lens.effective(bits), "{label}");
    }
    let held = old.what_can(scene.admin, person).await;
    let label = format!("round {round}: what {person} can");
    same(&held, &fresh.what_can(scene.admin, person).await, &label);
}

async fn clear_rules(scene: &Scene) {
    let iam = &scene.w.cloud.iam;
    let rules = iam.list_rules(scene.admin).await.expect("rules");
    for rule in rules.iter().filter(|rule| rule.builtin.is_none()) {
        iam.delete_rule(scene.admin, rule.id)
            .await
            .expect("deleted");
    }
}

#[sqlx::test]
async fn the_moved_rules_decide_exactly_as_the_old_ones(db: PgPool) {
    let scene = scene(db.clone()).await;
    let fresh = new::Iam::new(Db::new(db.clone()), Proof::default(), Arc::new(NodesOnly));
    let mut draw = Draw(0x2545_f491);
    let mut decided_by_a_rule = 0;
    for round in 0..ROUNDS {
        clear_rules(&scene).await;
        for number in 0..RULES {
            let fields = rule_of(&scene, &mut draw, number);
            let made = scene.w.cloud.iam.create_rule(scene.admin, &fields).await;
            decided_by_a_rule += u64::from(made.is_ok());
        }
        for person in &scene.people {
            compare_person(&scene, &fresh, *person, round).await;
        }
        let first = scene.nodes[0];
        let asked = Resource {
            kind: Kind::Node,
            id: first,
        };
        let again = new::Resource {
            kind: new::Kind::Node,
            id: first,
        };
        let who = scene
            .w
            .cloud
            .iam
            .who_can(scene.admin, catalogue::NODE_READ, asked);
        let fresh_who = fresh.who_can(scene.admin, catalogue::NODE_READ, again);
        same(
            &who.await,
            &fresh_who.await,
            &format!("round {round}: who can"),
        );
    }
    assert!(
        decided_by_a_rule > ROUNDS * RULES / 2,
        "{decided_by_a_rule} rules"
    );
}
