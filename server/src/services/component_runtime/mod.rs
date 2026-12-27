use std::{future::Future, sync::Arc};

use acloud_core::Cloud;
use acloud_platform::{Border, Host, LiveFeeds, Outward};
use acloud_runtime::ReadyApps;
use laravel::{Application, foundation::ApplicationBuilder};

mod agenda;
mod answer;
mod around;
mod audit;
mod authority;
mod badges;
mod changes;
mod door;
mod failure;
mod flight;
mod generations;
mod headers;
mod held_rooms;
mod install;
mod installations;
mod members;
mod newly_ready;
mod page;
mod page_files;
mod page_wire;
mod parts;
mod platform;
mod running;
mod serve;
mod surroundings;
mod tools;
mod wire;
mod work;

use around::Around;

pub(crate) use held_rooms::{Decided, Place, StreamPlace};

pub(crate) use agenda::AgendaItem;
pub(crate) use answer::{
    Asked as PageAsked, PageAnswer, Presentation, ShownFile, ShownPage, Source, Watched,
    logo_address,
};
pub(crate) use door::Engine;
use door::State;
pub(crate) use failure::RuntimeFailure;
pub(crate) use flight::Flight;
pub(crate) use generations::{Status, Switch, Target};
pub(crate) use headers::{RefusedResponse, forwarded_headers, response_headers};
pub(crate) use installations::{Asked, Installation, Installations, Outcome, Verdict, within};
pub(crate) use page::{Unheld, Visitor};
pub(crate) use page_wire::PageVisit;
pub(crate) use platform::{PendingMigration, SchemaFailure};
pub(crate) use serve::{Content, ServedReply, ServedRequest};
pub(crate) use tools::ToolFailure;
pub(crate) use wire::{Answer, HttpReply, HttpRequest};

pub(crate) fn register(builder: ApplicationBuilder) -> ApplicationBuilder {
    let around = Around::default();
    builder.with_services(move |services| {
        let surroundings = Arc::new(around.clone());
        services.instance(around.clone());
        services.instance(Installations::default());
        services.singleton(move |_| {
            let surroundings = surroundings.clone();
            async move { Ok(Engine::new(around::settings(), surroundings)) }
        });
        services.singleton(async |app| Ok(around::host(&*app.resolve::<Cloud>().await?)));
    })
}

async fn boot_and_start(app: &Application) -> laravel::Result<()> {
    app.boot().await?;
    let cloud = app.resolve::<Cloud>().await;
    let host = app.resolve::<Host>().await;
    let live = app.resolve::<LiveFeeds>().await;
    let border = app.resolve::<Border>().await;
    let ready = app.resolve::<ReadyApps>().await;
    let engine = app.resolve::<Engine>().await;
    engine
        .start(
            (*cloud).clone(),
            (*host).clone(),
            (*live).clone(),
            (*border).clone(),
            (*ready).clone(),
        )
        .await
        .map_err(framework)
}

pub(crate) async fn keep_parts(app: &Application) {
    let outward = app.resolve::<Outward>().await;
    app.resolve::<Around>().await.attach(app);
    app.resolve::<Engine>()
        .await
        .keep_parts(outward.into())
        .await;
}

pub(crate) async fn stop(app: &Application) -> laravel::Result<()> {
    app.resolve::<Engine>()
        .await
        .stop()
        .await
        .map_err(framework)
}

pub(crate) async fn run<T>(
    app: &Application,
    serve_and_drain: impl Future<Output = laravel::Result<T>>,
) -> laravel::Result<T> {
    let outcome = match boot_and_start(app).await {
        Ok(()) => {
            keep_parts(app).await;
            let engine = app.resolve::<Engine>().await;
            engine.follow_work(serve_and_drain).await
        }
        Err(error) => Err(error),
    };
    match (outcome, stop(app).await) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(error), Ok(())) | (Ok(_), Err(error)) => Err(error),
        (Err(error), Err(shutdown)) => Err(laravel::Error::msg(format!(
            "{error}; component runtime shutdown also failed: {shutdown}"
        ))),
    }
}

pub(crate) fn framework(error: RuntimeFailure) -> laravel::Error {
    laravel::Error::msg(error.to_string())
}
