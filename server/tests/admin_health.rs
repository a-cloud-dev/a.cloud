use crate::support;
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
        .equals("checks.4.id", "renderer")
        .equals("checks.6.id", "compiler")
        .equals("checks.7.id", "pluginStorage")
        .equals("checks.7.status", "ok")
        .equals("checks.8.id", "sandbox");
}
