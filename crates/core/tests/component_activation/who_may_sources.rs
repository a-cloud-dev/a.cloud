use acloud_core::iam::By;
use acloud_core::testing::committed;

use crate::samples::{index, source};
use crate::support::World;
use crate::who_may::Tried;

pub async fn trying_sources(world: &World, by: &By<'_>) -> Tried {
    let source = source();
    vec![
        (
            "add",
            committed(&world.cloud, async |tx| {
                acloud_apps::registries::add(tx, &source, by).await
            })
            .await
            .map(drop),
        ),
        (
            "record_sync",
            committed(&world.cloud, async |tx| {
                acloud_apps::registries::record_sync(tx, &source, "", by).await
            })
            .await
            .map_err(Into::into),
        ),
        (
            "still_current",
            committed(&world.cloud, async |tx| {
                acloud_apps::registries::still_current(tx, &source, by).await
            })
            .await
            .map_err(Into::into),
        ),
        (
            "replace",
            committed(&world.cloud, async |tx| {
                acloud_apps::artwork::replace(tx, "registry:source", &[], by).await
            })
            .await
            .map_err(Into::into),
        ),
        (
            "trust_registry",
            committed(&world.cloud, async |tx| {
                acloud_apps::trust(tx, acloud_apps::Trust::Registry("source"), true, by).await
            })
            .await,
        ),
    ]
}

pub async fn trying_tokens(world: &World, by: &By<'_>) -> Tried {
    let source = source();
    let at = (source.id.as_str(), source.url.as_str());
    let set = committed(&world.cloud, async |tx| {
        acloud_apps::registry_token::set_token(tx, at, "sealed", by).await
    });
    let set = set.await;
    let forgotten = committed(&world.cloud, async |tx| {
        acloud_apps::registry_token::forget_token(tx, at.0, by).await
    });
    let forgotten = forgotten.await;
    vec![
        ("set_token", set.map_err(Into::into)),
        ("forget_token", forgotten.map_err(Into::into)),
    ]
}

pub async fn trying_withdrawals(world: &World, by: &By<'_>) -> Tried {
    let source = source();
    let kept = committed(&world.cloud, async |tx| {
        acloud_apps::registries::keep_index(tx, &source, &index(None, &[]), by).await
    });
    let kept = kept.await;
    let overruled = committed(&world.cloud, async |tx| {
        acloud_apps::withdrawals::overrule(tx, ("app", "1.0.0"), by).await
    });
    let overruled = overruled.await;
    let answer = acloud_apps::authors::AuthorAnswer {
        app: "app",
        old_key: "b",
        new_key: "b",
        accepts: false,
    };
    let answered = committed(&world.cloud, async |tx| {
        acloud_apps::authors::answer_author(tx, answer, by).await
    });
    let answered = answered.await;
    let told = committed(&world.cloud, async |tx| {
        acloud_apps::index_age::tell_silence(tx, &source, by).await
    });
    let told = told.await;
    let forgot = committed(&world.cloud, async |tx| {
        acloud_apps::index_age::tell_future_date(tx, &source, by).await
    });
    let forgot = forgot.await;
    vec![
        ("keep_index", kept),
        ("overrule", overruled),
        ("answer_author", answered),
        ("tell_silence", told.map_err(Into::into)),
        ("tell_future_date", forgot.map_err(Into::into)),
    ]
}
