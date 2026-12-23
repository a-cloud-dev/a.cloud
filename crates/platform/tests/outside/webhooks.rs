use std::time::Duration;

use crate::world::{Built, Delivery, EVERY_WITHDRAWAL, Hook, Sent, World};

const PUSH: &[u8] = br#"{"ref":"refs/heads/main","commits":1}"#;
const SIGNATURE: &str = "X-Hub-Signature-256";
const SENDER: &str = "192.0.2.10";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn opened() -> Built<(World, Hook)> {
    let world = World::new()?;
    let hook = world.open_hook("git", "project-7")?;
    Ok((world, hook))
}

fn push<'a>(url: &'a str, signature: &'a str, body: &'a [u8]) -> Sent<'a> {
    Sent {
        url,
        header: Some((SIGNATURE, signature)),
        body,
        from: SENDER,
    }
}

#[test]
fn a_push_reaches_the_handler_of_its_project_once() -> Built<()> {
    let (world, hook) = opened()?;
    let signature = world.signed(&hook.secret, PUSH)?;

    assert_eq!(world.post(push(&hook.url, &signature, PUSH))?, 202);

    let expected = Delivery {
        about: "project-7".to_owned(),
        body: String::from_utf8_lossy(PUSH).into_owned(),
    };
    assert_eq!(world.delivered()?, [expected]);
    Ok(())
}

#[test]
fn a_guessed_address_is_one_404_whatever_it_guesses() -> Built<()> {
    let (world, hook) = opened()?;
    let signature = world.signed(&hook.secret, PUSH)?;
    let (start, key) = hook.url.rsplit_once('/').unwrap_or_default();
    assert!(key.len() >= 22, "128 bits: {key}");

    let wrong_key = format!("{start}/{}", "A".repeat(key.len()));
    let wrong_plugin = hook.url.replace("/hooks/", "/hooks/other-");
    for url in [wrong_key, wrong_plugin, format!("{}x", hook.url)] {
        assert_eq!(world.post(push(&url, &signature, PUSH))?, 404, "{url}");
    }
    assert!(world.delivered()?.is_empty());
    Ok(())
}

#[test]
fn a_forged_or_missing_signature_never_runs_the_plugin() -> Built<()> {
    let (world, hook) = opened()?;
    let of_another_secret = world.signed("not-the-secret", PUSH)?;
    let of_another_body = world.signed(&hook.secret, b"{}")?;

    for signature in [
        of_another_secret.as_str(),
        &of_another_body,
        "sha256=00",
        "",
    ] {
        assert_eq!(world.post(push(&hook.url, signature, PUSH))?, 401);
    }
    let unsigned = Sent {
        header: None,
        ..push(&hook.url, "", PUSH)
    };
    assert_eq!(world.post(unsigned)?, 401);
    assert!(world.delivered()?.is_empty());
    Ok(())
}

#[test]
fn a_replayed_body_is_dropped_within_its_window() -> Built<()> {
    let (world, hook) = opened()?;
    let signature = world.signed(&hook.secret, PUSH)?;
    assert_eq!(world.post(push(&hook.url, &signature, PUSH))?, 202);

    for after in [Duration::ZERO, 6 * DAY] {
        world.wait(after)?;
        assert_eq!(world.post(push(&hook.url, &signature, PUSH))?, 202);
    }
    assert_eq!(world.delivered()?.len(), 1);
    Ok(())
}

#[test]
fn a_body_over_the_limit_is_refused() -> Built<()> {
    let (world, hook) = opened()?;
    let huge = vec![b'a'; 1024 * 1024 + 1];
    let signature = world.signed(&hook.secret, &huge)?;

    assert_eq!(world.post(push(&hook.url, &signature, &huge))?, 413);
    assert!(world.delivered()?.is_empty());
    Ok(())
}

#[test]
fn a_body_that_trickles_in_is_cut_off() -> Built<()> {
    let (world, hook) = opened()?;

    assert_eq!(world.post_slowly(&hook.url, Duration::from_secs(60))?, 408);
    assert!(world.delivered()?.is_empty());
    Ok(())
}

#[test]
fn a_flood_of_one_sender_is_limited_and_others_still_arrive() -> Built<()> {
    let (world, hook) = opened()?;
    let answers = (0..2000)
        .map(|_| world.post(push(&hook.url, "sha256=00", PUSH)))
        .collect::<Built<Vec<u16>>>()?;
    assert!(answers.contains(&429));

    let signature = world.signed(&hook.secret, PUSH)?;
    let other = Sent {
        from: "198.51.100.4",
        ..push(&hook.url, &signature, PUSH)
    };
    assert_eq!(world.post(other)?, 202);
    Ok(())
}

#[test]
fn the_address_is_gone_at_once_when_the_plugin_may_no_longer() -> Built<()> {
    for how in EVERY_WITHDRAWAL {
        let (world, hook) = opened()?;
        let signature = world.signed(&hook.secret, PUSH)?;

        world.take_away(how)?;

        assert_eq!(world.post(push(&hook.url, &signature, PUSH))?, 404);
        assert!(world.delivered()?.is_empty());
    }
    Ok(())
}

#[test]
fn a_closed_hook_is_gone() -> Built<()> {
    let (world, hook) = opened()?;
    let signature = world.signed(&hook.secret, PUSH)?;

    world.close_hook("git", "project-7")?;

    assert_eq!(world.post(push(&hook.url, &signature, PUSH))?, 404);
    Ok(())
}
