use std::{future::Future, sync::Arc};

use acloud_core::Cloud;
use acloud_platform::{Border, Host, LiveFeeds, Outward};
use acloud_runtime::ReadyApps;
use laravel::{Application, foundation::ApplicationBuilder};

mod around;
mod headers;
mod installations;

pub(crate) use around::AppKeyVault;
use around::Around;

pub(crate) use acloud_engine::Failure as RuntimeFailure;
pub(crate) use acloud_engine::{
    AgendaItem, Answer, Content, Decided, Engine, Flight, HttpReply, HttpRequest, PageAnswer,
    PageAsked, PageVisit, PendingMigration, Place, Presentation, SchemaFailure, ServedReply,
    ServedRequest, SetChange, ShownFile, ShownPage, Source, Status, StreamPlace, Switch, Target,
    ToolFailure, Tried, Unheld, Visitor, WantedSecret, Watched, logo_address,
};
pub(crate) use headers::{RefusedResponse, forwarded_headers, response_headers};
pub(crate) use installations::{
    Asked, Installation, Installations, Outcome, Verdict, delivered, is_preparing, shown_to, within,
};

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
    let attached = app.resolve::<Around>().await.attach(app);
    app.resolve::<Engine>()
        .await
        .keep_parts(outward.into(), attached)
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
