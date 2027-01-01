use crate::component_http::fixtures::Fixture;
use crate::component_http::part_client::{Client, FIRST, Site, section};
use crate::component_http::store_world::Release;
use crate::free_ports::free_ports;

const PLACES: usize = 32;

#[tokio::test(flavor = "multi_thread")]
async fn an_app_is_installed_while_all_places_are_taken_and_waits_for_one() {
    let site = Site::open("none").await;
    let others: Vec<(&'static str, u16)> = free_ports::<PLACES>()
        .into_iter()
        .zip(1..)
        .map(|(port, number)| (&*format!("scanner-n{number}").leak(), port))
        .collect();
    let releases: Vec<Release> = others
        .iter()
        .map(|(id, port)| Release {
            id,
            sections: section(*port, "none"),
            ..site.release("1.0.0", Fixture::Scanner)
        })
        .collect();
    site.shelf.publish(&releases);
    site.world.sync().await;

    for (id, _) in &others {
        site.world.take_offer(id).await;
    }

    let check = site.health_until("warning").await;
    let facts = check["facts"].to_string();
    let reason = "too many plugins with connections are running";
    assert_eq!(facts.matches(reason).count(), 1, "{facts}");
    let is_waiting = |id: &str| facts.contains(&format!("{id}: {reason}"));
    let (waiting, running): (Vec<_>, Vec<_>) = others.iter().partition(|(id, _)| is_waiting(id));
    let [(_, late)] = waiting[..] else {
        unreachable!("one app waits: {facts}");
    };
    for (_, port) in running {
        let mut client = Client::plain(FIRST, port).await.expect("an open port");
        assert_eq!(client.ask("echo here").await, "here");
    }

    site.switch(false).await;

    assert_eq!(site.health_until("ok").await["status"], "ok");
    let mut client = Client::plain(FIRST, late).await.expect("an open port");
    assert_eq!(client.ask("step add first").await, "step kept");
}
