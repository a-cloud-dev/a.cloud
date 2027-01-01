use std::collections::BTreeSet;

use acloud_base::audit::Recorded;
use acloud_core::Cloud;
use acloud_core::users::deletion::Fate;
use acloud_people::By;
use serde_json::Value;

use crate::component_http::recorded::{Person, on, recorded_on};
use crate::component_http::world::World;
use crate::support;

const ENDS: [&str; 2] = ["admin.user.erased", "admin.team_folder.erased"];

pub fn is_no_end(row: &Recorded) -> bool {
    !ENDS.contains(&row.action.as_str())
}

pub async fn calls_of_deletions(world: &World) -> BTreeSet<String> {
    let cloud = world.app.resolve::<Cloud>().await;
    let leaver = support::member(&world.app, "leaver", false).await.user.id;
    let by = By::System("test");
    let removed = cloud.users.remove(&by, leaver, Fate::Keep, 30).await;
    removed.expect("a deleted person");
    let team = cloud.teams.create("Old", None).await.expect("a team");
    cloud.teams.delete(team.id).await.expect("a deleted team");

    let mut called = BTreeSet::new();
    for (route, id, kind, name) in [
        ("DELETE /admin/users/{id}/purge", leaver, "user", "leaver"),
        (
            "DELETE /admin/team-folders/{id}/purge",
            team.id,
            "team_folder",
            "Old",
        ),
    ] {
        let person = Person {
            call: on(route, &id.to_string(), &Value::Null),
            object: (kind, name.to_owned()),
        };
        called.insert(recorded_on(world, person).await.1);
    }
    called
}
