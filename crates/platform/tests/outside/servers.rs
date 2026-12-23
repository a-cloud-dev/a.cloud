use std::time::Duration;

use crate::world::{Built, EVERY_WITHDRAWAL, Entry, Refusal, World};

const HOST: &str = "tracker.example.test";
const HOOK: &str = "https://tracker.example.test/run";
const HOME: &str = "10.0.0.5";
const KEY: &str = "hunter2-very-secret";

fn entry(host: &str, in_my_network: bool) -> Entry<'_> {
    Entry {
        name: "requests",
        host,
        in_my_network,
    }
}

fn own_server(address: &str, in_my_network: bool) -> Built<World> {
    let world = World::new()?;
    world.resolves(HOST, &[address])?;
    world.approve(entry(HOST, in_my_network))?;
    Ok(world)
}

#[test]
fn a_server_in_the_own_network_is_reached_with_its_secret() -> Built<()> {
    let world = own_server(HOME, true)?;
    assert_eq!(world.servers("requests")?, [HOST]);
    world.keep_secret("key", KEY, HOST)?;

    assert_eq!(world.fetch(HOOK, Some("key"))?, Ok(200));

    let seen = world.requests_seen()?;
    assert!(seen[0].contains(&format!("authorization: Bearer {KEY}")));
    Ok(())
}

#[test]
fn a_private_address_needs_the_tick() -> Built<()> {
    let world = own_server(HOME, false)?;

    assert_eq!(world.fetch(HOOK, None)?, Err(Refusal::Denied));
    assert!(world.requests_seen()?.is_empty());
    Ok(())
}

#[test]
fn a_new_address_of_the_same_name_needs_no_new_approval() -> Built<()> {
    let world = own_server(HOME, true)?;
    world.resolves(HOST, &["10.0.0.99"])?;

    assert_eq!(world.fetch(HOOK, None)?, Ok(200));
    Ok(())
}

#[test]
fn loopback_link_local_and_metadata_are_refused_even_with_the_tick() -> Built<()> {
    for address in ["127.0.0.1", "::1", "169.254.169.254", "fe80::1", "0.0.0.0"] {
        let world = own_server(address, true)?;

        assert_eq!(world.fetch(HOOK, None)?, Err(Refusal::Denied), "{address}");
        assert!(world.requests_seen()?.is_empty());
    }
    Ok(())
}

#[test]
fn a_redirect_inwards_is_refused() -> Built<()> {
    let world = own_server("203.0.113.7", false)?;
    for inside in ["https://10.0.0.9/", "https://169.254.169.254/latest"] {
        world.redirects(HOOK, inside)?;

        assert_eq!(world.fetch(HOOK, None)?, Err(Refusal::Denied), "{inside}");
    }
    assert_eq!(world.requests_seen()?.len(), 2);
    Ok(())
}

#[test]
fn a_secret_of_a_server_goes_to_no_other_host() -> Built<()> {
    let world = own_server("203.0.113.7", false)?;
    world.keep_secret("key", KEY, HOST)?;
    let elsewhere = "https://api.example.test/collect";

    assert_eq!(world.fetch(elsewhere, Some("key"))?, Err(Refusal::Denied));
    world.approve(entry("other.example.test", false))?;
    assert_eq!(world.fetch(HOOK, Some("key"))?, Err(Refusal::Denied));
    assert!(world.requests_seen()?.is_empty());
    Ok(())
}

#[test]
fn the_tick_of_one_server_opens_no_other_host() -> Built<()> {
    let world = own_server(HOME, true)?;
    assert_eq!(world.fetch(HOOK, None)?, Ok(200));
    world.resolves("api.example.test", &[HOME])?;

    let declared = world.fetch("https://api.example.test/", None)?;

    assert_eq!(declared, Err(Refusal::Denied));
    assert_eq!(world.requests_seen()?.len(), 1);
    Ok(())
}

#[test]
fn a_plugin_cannot_add_a_server() -> Built<()> {
    let world = World::new()?;

    let answer = world.plugin_approves(entry("internal.example.test", true))?;

    assert_eq!(answer, Err(Refusal::Denied));
    assert!(world.servers("requests")?.is_empty());
    Ok(())
}

#[test]
fn the_server_is_refused_at_once_when_the_plugin_may_no_longer() -> Built<()> {
    for how in EVERY_WITHDRAWAL {
        let world = own_server(HOME, true)?;
        assert_eq!(world.fetch(HOOK, None)?, Ok(200));

        world.take_away(how)?;

        assert_eq!(world.fetch(HOOK, None)?, Err(Refusal::Denied));
        assert_eq!(world.requests_seen()?.len(), 1);
    }
    Ok(())
}

#[test]
fn a_token_of_a_secret_needs_a_bounded_lifetime() -> Built<()> {
    let world = own_server(HOME, true)?;
    world.keep_secret("key", KEY, HOST)?;
    let hours = |count: u64| Duration::from_secs(count * 60 * 60);

    let token = world.sign_jwt("key", hours(6))?;

    assert!(token.is_ok_and(|token| token.split('.').count() == 3 && !token.contains(KEY)));
    for refused in [Duration::ZERO, hours(7)] {
        assert_eq!(world.sign_jwt("key", refused)?, Err(Refusal::Invalid));
    }
    assert_eq!(world.sign_jwt("unknown", hours(1))?, Err(Refusal::Denied));
    Ok(())
}
