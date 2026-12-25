use laravel::testing::prelude::*;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

fn plugin(
    id: &'static str,
    fixture: Fixture,
    scopes: &'static str,
    sections: &'static str,
) -> Release {
    Release {
        scopes,
        sections,
        ..release(id, "1.0.0", fixture)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_app_learns_from_the_server_which_app_calls_it() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    let peers = "[peers]\noptional = [\"diary\"]\n";
    shelf.publish(&[
        plugin("asker", Fixture::Asker, "", peers),
        plugin(
            "diary",
            Fixture::WhoDiary,
            r#""acloud:platform/identity""#,
            "",
        ),
    ]);
    world.subscribe(&shelf).await;
    world.take_offer("asker").await;
    world.take_offer("diary").await;

    let response = world
        .app
        .get("/plugins/asker/api/today")
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;

    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(response.text(), "diary says 50");
}
