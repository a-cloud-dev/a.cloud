#![expect(clippy::expect_used)]

use crate::support;
use acloud_base::Ask;
use acloud_base::audit::{Filter, search};
use acloud_core::Cloud;
use laravel::testing::prelude::*;

#[laravel::test(app = support::app)]
async fn only_administrators_see_the_health_page(app: Application) {
    let member = support::member(&app, "mia", false).await;
    let admin = support::member(&app, "root", true).await;

    app.get("/admin/health")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.get("/admin/health")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Health");
}

#[laravel::test(app = support::app)]
async fn the_checks_name_each_part_and_the_database_passes(app: Application) {
    let admin = support::member(&app, "root", true).await;

    let page = app.get("/admin/health").acting_as(&admin).await;
    let inertia = page.assert_inertia();
    inertia
        .equals("checks.0.id", "database")
        .equals("checks.0.status", "ok")
        .equals("checks.1.id", "blobs")
        .equals("checks.2.id", "search")
        .equals("checks.3.id", "outgoing")
        .equals("checks.4.id", "servers")
        .equals("checks.5.id", "renderer")
        .equals("checks.7.id", "compiler")
        .equals("checks.8.id", "pluginStorage")
        .equals("checks.8.status", "ok")
        .equals("checks.9.id", "sandbox");
}

async fn given_up_jobs(app: &Application, owner: i64) {
    let cloud = app.resolve::<Cloud>().await;
    let root = cloud.files().root(owner).await.expect("root");
    cloud
        .files()
        .create_dir(owner, root.node.id, "Salaries")
        .await
        .expect("folder");
    acloud_search::testing::give_up(&cloud.base, "storage failure")
        .await
        .expect("give up");
}

#[laravel::test(app = support::app)]
async fn given_up_search_jobs_are_told_by_reason_without_names(app: Application) {
    let admin = support::member(&app, "root", true).await;
    given_up_jobs(&app, admin.user.id).await;

    let page = app.get("/admin/health").acting_as(&admin).await;

    let inertia = page.assert_inertia();
    inertia.equals("givenUp.0.reason", "storage failure");
    let told = inertia.prop("givenUp").expect("given up").to_string();
    assert!(!told.contains("Salaries"), "{told}");
}

#[laravel::test(app = support::app)]
async fn only_administrators_try_given_up_search_jobs_again_and_it_is_recorded(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let member = support::member(&app, "mia", false).await;
    given_up_jobs(&app, admin.user.id).await;

    app.post("/admin/search/retry")
        .acting_as(&member)
        .header("accept", "application/json")
        .await
        .assert_forbidden();
    app.post("/admin/search/retry")
        .acting_as(&admin)
        .from("/admin/health")
        .await
        .assert_redirect_back();

    let page = app.get("/admin/health").acting_as(&admin).await;
    page.assert_inertia()
        .equals("givenUp", serde_json::json!([]));
    assert_eq!(recorded(&app, "admin.search.retry").await, 2);
}

async fn recorded(app: &Application, action: &str) -> usize {
    let cloud = app.resolve::<Cloud>().await;
    let filter = Filter {
        action: Some(action.to_owned()),
        ..Filter::default()
    };
    let mut c = cloud.base.connection().await.expect("connection");
    let found = search(&mut c, &filter, &Ask::first(50)).await;
    found.expect("events").items.len()
}
