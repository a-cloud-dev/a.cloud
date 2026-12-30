use acloud_core::capabilities::authorization::room_rights;
use acloud_rights::identity::actor;
use std::time::Instant;

use acloud_base::rights::WITHDRAWN_WITHIN;
use acloud_core::Cloud;
use acloud_core::capabilities::RoomRights;
use acloud_core::iam::{Condition, Effect, RuleFields};
use acloud_rights::resources::{Grantee, Resources, RoomGuard, RoomRight, Watcher};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};
use serde_json::json;

use crate::component_http::live::{Editing, editing};
use crate::component_http::platform::{SCHEMA, release};
use crate::component_http::world::World;

const DRAFTS: &str = "[[resources]]\nkind = \"draft\"\nactions = [\"share\"]\nto_see = \"share\"\nlive = \"guarded\"\n";
const NOTHING: RoomRights = RoomRights {
    read: false,
    write: false,
};
const READING: RoomRights = RoomRights {
    read: true,
    write: false,
};
const WRITING: RoomRights = RoomRights {
    read: true,
    write: true,
};

struct Wiki {
    resources: Resources,
    plugin: &'static str,
    digest: String,
    owner: i64,
    member: i64,
}

fn right(id: &str, action: &str) -> RoomRight {
    RoomRight {
        kind: "note".to_owned(),
        id: id.to_owned(),
        action: action.to_owned(),
    }
}

fn guard() -> RoomGuard {
    RoomGuard {
        read: vec![
            vec![right("space", "edit")],
            vec![right("lock", "edit"), right("space", "share")],
        ],
        write: vec![vec![right("lock", "share")]],
    }
}

fn of_the_space() -> RoomGuard {
    RoomGuard {
        read: vec![vec![right("space", "edit")]],
        write: Vec::new(),
    }
}

impl Wiki {
    async fn new(world: &World, plugin: &'static str, digest: String) -> Self {
        let cloud = world.app.resolve::<Cloud>().await;
        let wiki = Self {
            resources: Resources::new(cloud.known_rights.clone()),
            plugin,
            digest,
            owner: world.admin.user.id,
            member: world.member.user.id,
        };
        let member = wiki.called_by(Principal::User(wiki.member));
        let met = actor(&cloud.known_rights, &member, &mut None).await;
        met.expect("the member opened the app once");
        for (kind, id) in [("note", "space"), ("note", "lock"), ("draft", "page")] {
            let registered = wiki.resources.register(&wiki.owns(), kind, id).await;
            registered.expect("registered");
        }
        wiki
    }

    async fn of_notes(world: &World) -> Self {
        let digest = release(world, "1.0.0", DRAFTS, &[SCHEMA]).await;
        Self::new(world, "notes", digest).await
    }

    async fn of_an_open_app(editing: &mut Editing) -> Self {
        let cloud = editing.world.app.resolve::<Cloud>().await;
        let installed =
            acloud_apps::releases(&mut cloud.connection().await.expect("a connection")).await;
        let gallery = installed
            .expect("installed")
            .into_iter()
            .find(|found| found.plugin == "gallery");
        let digest = gallery.expect("the gallery").digest;
        let wiki = Self::new(&editing.world, "gallery", digest).await;
        editing.room = "draft/page".to_owned();
        wiki
    }

    fn called_by(&self, principal: Principal) -> Invocation {
        Invocation {
            scope: String::new(),
            generation: 0,
            tenant: "default".to_owned(),
            plugin: self.plugin.to_owned(),
            digest: self.digest.clone(),
            principal,
            agent_key: None,
            is_unattended: false,
        }
    }

    fn owns(&self) -> Invocation {
        self.called_by(Principal::User(self.owner))
    }

    async fn share(&self, kind: &str, id: &str, actions: &[&str]) -> i64 {
        let grantee = Grantee::User(self.member);
        let actions: Vec<String> = actions.iter().map(|one| (*one).to_owned()).collect();
        let shared = self
            .resources
            .share(&self.owns(), kind, id, grantee, &actions)
            .await;
        shared.expect("shared").id
    }

    async fn revoke(&self, share: i64) {
        let revoked = self.resources.revoke_share(&self.owns(), share).await;
        revoked.expect("revoked");
    }

    async fn say(&self, by: &Invocation, guard: &RoomGuard) -> Result<(), CapabilityError> {
        self.resources
            .guard_live_room(by, "draft", "page", guard)
            .await
    }

    async fn rights(&self) -> RoomRights {
        let watcher = Watcher {
            tenant: "default",
            plugin: self.plugin,
            user: self.member,
        };
        let rights = room_rights(&self.resources, watcher, &self.digest, ("draft", "page")).await;
        rights.expect("rights")
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_room_may_take_its_rights_from_several_things() {
    let world = World::new().await;
    let wiki = Wiki::of_notes(&world).await;
    wiki.share("draft", "page", &["share"]).await;
    assert_eq!(wiki.rights().await, NOTHING);
    wiki.say(&wiki.owns(), &guard()).await.expect("guarded");
    assert_eq!(wiki.rights().await, NOTHING);

    let space = wiki.share("note", "space", &["edit"]).await;
    assert_eq!(wiki.rights().await, NOTHING);
    wiki.share("note", "lock", &["edit"]).await;
    assert_eq!(wiki.rights().await, READING);
    wiki.share("note", "lock", &["edit", "share"]).await;
    assert_eq!(wiki.rights().await, WRITING);
    wiki.revoke(space).await;
    assert_eq!(wiki.rights().await, NOTHING);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_against_the_thing_itself_closes_a_guarded_room() {
    let mut editing = editing().await;
    let wiki = Wiki::of_an_open_app(&mut editing).await;
    wiki.share("note", "space", &["edit"]).await;
    wiki.say(&wiki.owns(), &of_the_space())
        .await
        .expect("guarded");
    assert_eq!(wiki.rights().await, WRITING);

    let cloud = editing.world.app.resolve::<Cloud>().await;
    let fields = RuleFields {
        name: "keep out".to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["plugin:gallery:draft:share".to_owned()],
        principal: Some(acloud_core::iam::Principal::User(wiki.member)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };
    cloud
        .iam
        .create_rule(&cloud.by(wiki.owner), &fields)
        .await
        .expect("a rule");

    assert_eq!(wiki.rights().await, NOTHING);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_person_who_may_share_the_thing_says_its_guard() {
    let world = World::new().await;
    let wiki = Wiki::of_notes(&world).await;
    wiki.share("note", "space", &["edit", "share"]).await;
    let member = wiki.called_by(Principal::User(wiki.member));
    let job = wiki.called_by(Principal::Service("job".to_owned()));
    let mut stranger = wiki.owns();
    stranger.plugin = "other".to_owned();

    for by in [&member, &job, &stranger] {
        assert!(wiki.say(by, &of_the_space()).await.is_err(), "{by:?}");
    }
    wiki.share("draft", "page", &["share"]).await;
    wiki.say(&member, &of_the_space()).await.expect("shares it");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guard_names_only_what_is_there_for_a_kind_that_takes_one() {
    let world = World::new().await;
    let wiki = Wiki::of_notes(&world).await;
    let owner = wiki.owns();
    let naming = |id: &str, action: &str| RoomGuard {
        read: vec![vec![right(id, action)]],
        write: Vec::new(),
    };
    let empty = RoomGuard {
        read: Vec::new(),
        write: Vec::new(),
    };

    assert!(wiki.say(&owner, &naming("space", "admire")).await.is_err());
    assert!(wiki.say(&owner, &empty).await.is_err());
    let unregistered = wiki.say(&owner, &naming("nowhere", "edit")).await;
    assert!(matches!(unregistered, Err(CapabilityError::NotFound)));
    let without_live = wiki
        .resources
        .guard_live_room(&owner, "note", "space", &of_the_space())
        .await;
    assert!(matches!(without_live, Err(CapabilityError::Invalid(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn who_loses_a_required_right_is_out_of_the_open_room_within_a_second() {
    let mut editing = editing().await;
    let wiki = Wiki::of_an_open_app(&mut editing).await;
    wiki.share("draft", "page", &["share"]).await;
    let space = wiki.share("note", "space", &["edit"]).await;
    let lock = wiki.share("note", "lock", &["edit", "share"]).await;
    wiki.say(&wiki.owns(), &guard()).await.expect("guarded");
    let mut page = editing
        .open(&editing.world.database.process().await.into_router())
        .await;
    let member = editing.join(&mut page).await;
    assert_eq!(editing.type_in(&member, 0, "a").await["outcome"], "stored");

    let since = Instant::now();
    wiki.revoke(lock).await;
    assert_eq!(page.message("closed").await["reason"], "revoked");
    assert!(since.elapsed() < WITHDRAWN_WITHIN, "{:?}", since.elapsed());
    wiki.share("note", "lock", &["edit"]).await;
    let mut page = editing
        .open(&editing.world.database.process().await.into_router())
        .await;
    let body = json!({ "stream": page.name, "digest": editing.digest, "after": null });
    assert_eq!(editing.post("join", body).await.0, 200);
    assert_eq!(page.message("joined").await["write"], false);

    let since = Instant::now();
    wiki.revoke(space).await;
    assert_eq!(page.message("closed").await["reason"], "revoked");
    assert!(since.elapsed() < WITHDRAWN_WITHIN, "{:?}", since.elapsed());
    let body = json!({ "member": member, "after": 1, "batch": "late", "ops": ["b"] });
    assert_eq!(editing.post("ops", body).await.0, 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_a_guard_names_and_that_is_deleted_closes_the_room() {
    let mut editing = editing().await;
    let wiki = Wiki::of_an_open_app(&mut editing).await;
    wiki.share("draft", "page", &["share"]).await;
    wiki.share("note", "space", &["edit"]).await;
    wiki.share("note", "lock", &["edit", "share"]).await;
    wiki.say(&wiki.owns(), &guard()).await.expect("guarded");
    let mut page = editing
        .open(&editing.world.database.process().await.into_router())
        .await;
    let member = editing.join(&mut page).await;

    let since = Instant::now();
    let removed = wiki
        .resources
        .unregister(&wiki.owns(), "note", "lock")
        .await;
    removed.expect("unregistered");

    assert_eq!(page.message("closed").await["reason"], "revoked");
    assert!(since.elapsed() < WITHDRAWN_WITHIN, "{:?}", since.elapsed());
    assert_eq!(wiki.rights().await, NOTHING);
    let body = json!({ "member": member, "after": 0, "batch": "late", "ops": ["a"] });
    assert_eq!(editing.post("ops", body).await.0, 403);
}
