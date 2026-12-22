use laravel::testing::prelude::*;
use serde_json::json;

use crate::mail_web::world::setup;

#[laravel::test(app = crate::support::app)]
async fn the_signature_is_kept_per_person_and_comes_with_the_page(app: Application) {
    let s = setup(&app).await;
    let saved = app
        .put("/mail/settings")
        .acting_as(&s.alice)
        .json(json!({ "signature": "Best,\r\nAnna  " }))
        .await;
    saved.assert_ok();
    assert_eq!(saved.json()["signature"], "Best,\nAnna");
    app.get("/mail")
        .acting_as(&s.alice)
        .await
        .assert_inertia()
        .equals("settings.signature", "Best,\nAnna");
    app.get("/mail")
        .acting_as(&s.bob)
        .await
        .assert_inertia()
        .equals("settings.signature", "");
    app.put("/mail/settings")
        .acting_as(&s.alice)
        .json(json!({ "signature": null }))
        .await
        .assert_ok();
    app.get("/mail")
        .acting_as(&s.alice)
        .await
        .assert_inertia()
        .equals("settings.signature", "");
}

#[laravel::test(app = crate::support::app)]
async fn suggestions_come_from_the_own_mail_history_only(app: Application) {
    let s = setup(&app).await;
    let found = app.get("/mail/suggestions?q=car").acting_as(&s.alice).await;
    found.assert_ok();
    assert_eq!(found.json()[0]["address"], "carol@elsewhere.example");
    assert_eq!(found.json()[0]["name"], "Carol");
    let none = app.get("/mail/suggestions?q=car").acting_as(&s.bob).await;
    assert_eq!(none.json().as_array().expect("array").len(), 0);
    let short = app.get("/mail/suggestions?q=c").acting_as(&s.alice).await;
    assert_eq!(short.json().as_array().expect("array").len(), 0);
}
