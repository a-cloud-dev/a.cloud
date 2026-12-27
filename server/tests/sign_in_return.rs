#![expect(clippy::expect_used)]

use crate::support;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

fn version_of(page: &TestResponse) -> String {
    let page = page.text();
    let (_, version) = page.split_once("\"version\":\"").expect("a version");
    version.split('"').next().expect("its end").to_owned()
}

async fn page_after_sign_in(app: &Application, asked: &[(&str, &str, &str)]) -> String {
    let mut last = app.get("/login").await;
    let version = version_of(&last);
    for (path, mode, destination) in asked {
        let request = app.get(*path).with_cookies_from(&last);
        let answer = match *mode {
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
        if !cookies_of(&answer).is_empty() {
            last = answer;
        }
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

struct Ended {
    app: Application,
    old: TestResponse,
    version: String,
}

const BEHIND: [(&str, &[(&str, &str)]); 5] = [
    (
        "/news/stream",
        &[("sec-fetch-mode", "cors"), ("sec-fetch-dest", "empty")],
    ),
    (
        "/files",
        &[("sec-fetch-mode", "no-cors"), ("sec-fetch-dest", "image")],
    ),
    ("/files", &[("x-inertia", "true"), ("x-page-reload", "on")]),
    ("/news/stream", &[("accept", "text/event-stream")]),
    ("/share-targets", &[("accept", "application/json")]),
];

impl Ended {
    async fn new(app: Application) -> Self {
        support::member(&app, "alice", false).await;
        let old = sign_in(&app, None).await;
        let elsewhere = sign_in(&app, None).await;
        app.delete("/account/sessions")
            .from("/account/sessions")
            .with_cookies_from(&elsewhere)
            .await
            .assert_redirect_back();
        let version = version_of(&app.get("/login").await);
        Self { app, old, version }
    }

    async fn behind(&self, (path, headers): (&str, &[(&str, &str)])) -> TestResponse {
        let request = self.app.get(path).with_cookies_from(&self.old);
        let request = request.header("x-inertia-version", &self.version);
        let request = headers.iter().fold(request, |request, (name, value)| {
            request.header(name, *value)
        });
        request.await
    }

    async fn visit(&self, page: &str) -> TestResponse {
        self.app.get(page).with_cookies_from(&self.old).await
    }

    async fn form(&self) -> TestResponse {
        self.app
            .put("/account/profile")
            .with_cookies_from(&self.old)
            .header("x-inertia", "true")
            .form([("displayName", "Pia")])
            .await
    }
}

async fn sign_in(app: &Application, before: Option<&TestResponse>) -> TestResponse {
    let mut request = app.post("/login");
    if let Some(before) = before {
        request = request.with_cookies_from(before);
    }
    request
        .form([("login", "alice"), ("password", support::PASSWORD)])
        .await
}

async fn page_from(app: &Application, before: &TestResponse) -> String {
    let answer = sign_in(app, Some(before)).await;
    answer.headers()["location"]
        .to_str()
        .expect("a page")
        .to_owned()
}

fn cookies_of(answer: &TestResponse) -> Vec<String> {
    let cookies = answer.headers().get_all("set-cookie").iter();
    cookies
        .filter_map(|cookie| cookie.to_str().ok()?.split_once('='))
        .map(|(name, _)| name.to_owned())
        .collect()
}

#[laravel::test(app = support::app)]
async fn what_a_page_loads_by_itself_with_an_ended_sign_in_is_refused_without_a_cookie(
    app: Application,
) {
    let ended = Ended::new(app).await;

    for turn in 0..2 {
        for behind in BEHIND {
            let answer = ended.behind(behind).await;
            assert_eq!(answer.status().as_u16(), 401, "{turn} {behind:?}");
            assert_eq!(cookies_of(&answer), [""; 0], "{turn} {behind:?}");
        }
    }
    let visit = ended.visit("/account/security").await;
    visit.assert_redirect_to("/login");
    assert!(cookies_of(&visit).contains(&"acloud_session".to_owned()));
    let late = ended.behind(BEHIND[0]).await;
    assert_eq!(late.status().as_u16(), 401);
    assert_eq!(cookies_of(&late), [""; 0]);
    assert_eq!(page_from(&ended.app, &visit).await, "/account/security");
}

#[laravel::test(app = support::app)]
async fn a_form_sent_with_an_ended_sign_in_is_refused_every_time_and_changes_nothing(
    app: Application,
) {
    let ended = Ended::new(app).await;

    for _ in 0..2 {
        let answer = ended.form().await;
        assert_eq!(answer.status().as_u16(), 401);
        assert_eq!(cookies_of(&answer), [""; 0]);
    }

    let again = sign_in(&ended.app, Some(&ended.old)).await;
    let account = ended.app.get("/account").with_cookies_from(&again).await;
    account.assert_ok();
    assert!(!account.text().contains("Pia"));
}

#[laravel::test(app = support::app)]
async fn two_tabs_with_an_ended_sign_in_each_lead_to_a_page_that_was_asked_for(app: Application) {
    let ended = Ended::new(app).await;

    let first = ended.visit("/account/security").await;
    let second = ended.visit("/account/apps").await;

    first.assert_redirect_to("/login");
    second.assert_redirect_to("/login");
    assert_eq!(page_from(&ended.app, &second).await, "/account/apps");
    assert_eq!(page_from(&ended.app, &first).await, "/account/security");
}

#[laravel::test(app = support::app)]
async fn the_page_after_the_sign_in_is_always_a_path_of_ours(app: Application) {
    support::member(&app, "alice", false).await;

    for host in ["evil.example", "localhost"] {
        let asked = app
            .get("/account/security?tab=1")
            .header("host", host)
            .header("x-forwarded-host", host)
            .await;
        let page = page_from(&app, &asked).await;
        assert_eq!(page, "/account/security?tab=1", "{host}");
    }
}
