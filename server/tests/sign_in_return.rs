#![expect(clippy::expect_used)]

use crate::support;
use laravel::testing::prelude::*;

async fn page_after_sign_in(app: &Application, asked: &[(&str, &str, &str)]) -> String {
    let mut last = app.get("/login").await;
    let form = last.text();
    let (_, version) = form.split_once("\"version\":\"").expect("a version");
    let version = version.split('"').next().expect("its end").to_owned();
    for (path, mode, destination) in asked {
        let request = app.get(*path).with_cookies_from(&last);
        last = match *mode {
            "" => request.await,
            "inertia" => {
                request
                    .header("x-inertia", "true")
                    .header("x-inertia-version", &version)
                    .header("sec-fetch-mode", "cors")
                    .header("sec-fetch-dest", *destination)
                    .await
            }
            mode => {
                request
                    .header("sec-fetch-mode", mode)
                    .header("sec-fetch-dest", *destination)
                    .await
            }
        };
    }
    let login = app
        .post("/login")
        .with_cookies_from(&last)
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await;
    let page = login.headers()["location"].to_str().expect("a page");
    let from = page.find("/account").or_else(|| page.find("/news"));
    page[from.or_else(|| page.find("/files")).expect("a known page")..].to_owned()
}

#[laravel::test(app = support::app)]
async fn only_a_page_a_person_goes_to_is_shown_after_the_sign_in(app: Application) {
    support::member(&app, "alice", false).await;
    let page = ("/account", "navigate", "document");
    let visit = ("/account", "inertia", "empty");
    let of_an_old_browser = ("/account", "", "");
    for asked in [page, visit, of_an_old_browser] {
        assert_eq!(
            page_after_sign_in(&app, &[asked]).await,
            "/account",
            "{asked:?}"
        );
    }

    for behind in [
        ("/files", "navigate", "iframe"),
        ("/news/stream", "cors", "empty"),
        ("/admin/users", "cors", "empty"),
        ("/files", "no-cors", "image"),
    ] {
        assert_eq!(
            page_after_sign_in(&app, &[page, behind]).await,
            "/account",
            "{behind:?}"
        );
    }
}

#[laravel::test(app = support::app)]
async fn a_guest_gets_a_refusal_for_what_the_browser_asks_for_on_its_own(app: Application) {
    let stream = app
        .get("/news/stream")
        .header("sec-fetch-mode", "cors")
        .header("sec-fetch-dest", "empty")
        .await;

    assert_eq!(stream.status().as_u16(), 401);
}

#[laravel::test(app = support::app)]
async fn a_guest_who_sends_a_form_of_a_page_is_refused_instead_of_led_away(app: Application) {
    let form = [("displayName", "Pia")];
    let visit = app.put("/account/profile").header("x-inertia", "true");

    assert_eq!(visit.form(form).await.status().as_u16(), 401);

    let without_script = app.put("/account/profile").form(form).await;
    without_script.assert_redirect_to("/login");
}
