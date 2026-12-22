#![expect(clippy::expect_used)]

use crate::support;
use acloud_core::Cloud;
use laravel::Application;
use laravel::testing::prelude::*;

const OUTLOOK_REQUEST: &str = r#"<?xml version="1.0" encoding="utf-8"?><Autodiscover xmlns="http://schemas.microsoft.com/exchange/autodiscover/outlook/requestschema/2006"><Request><EMailAddress>henry@here.example</EMailAddress><AcceptableResponseSchema>http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a</AcceptableResponseSchema></Request></Autodiscover>"#;

fn mail_app() -> Application {
    app::testing::configure()
        .with_env("MAIL_HOSTNAME", "mail.here.example")
        .with_env("APP_URL", "https://cloud.here.example")
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

async fn serve_domain(app: &Application, name: &str) -> i64 {
    let cloud = app.resolve::<Cloud>().await;
    cloud.mail.add_domain(name).await.expect("domain").id
}

#[laravel::test(app = mail_app)]
async fn thunderbird_finds_mail_calendar_and_contacts_for_a_served_domain(app: Application) {
    serve_domain(&app, "here.example").await;
    for path in [
        "/mail/config-v1.1.xml?emailaddress=henry@here.example",
        "/.well-known/autoconfig/mail/config-v1.1.xml?emailaddress=HENRY@Here.Example",
    ] {
        let response = app.get(path).await;
        response.assert_ok();
        let xml = response.text();
        assert!(xml.contains("<domain>here.example</domain>"), "{xml}");
        assert!(
            xml.contains(
                "<hostname>mail.here.example</hostname><port>993</port><socketType>SSL</socketType>"
            ),
            "{xml}"
        );
        assert!(
            xml.contains(
                "<hostname>mail.here.example</hostname><port>465</port><socketType>SSL</socketType>"
            ),
            "{xml}"
        );
        assert!(
            xml.contains("<serverURL>https://cloud.here.example/remote.php/dav/</serverURL>"),
            "{xml}"
        );
    }
}

#[laravel::test(app = mail_app)]
async fn thunderbird_reads_the_domain_from_the_autoconfig_host(app: Application) {
    serve_domain(&app, "here.example").await;
    let response = app
        .get("/mail/config-v1.1.xml")
        .header("host", "autoconfig.here.example")
        .await;
    response.assert_ok();
    assert!(response.text().contains("<domain>here.example</domain>"));
}

#[laravel::test(app = mail_app)]
async fn domains_the_server_does_not_serve_get_nothing(app: Application) {
    let off = serve_domain(&app, "off.example").await;
    let cloud = app.resolve::<Cloud>().await;
    cloud
        .mail
        .set_domain_enabled(off, false)
        .await
        .expect("disable");
    for address in [
        "henry@other.example",
        "henry@off.example",
        "not%20an%20address",
    ] {
        app.get(format!("/mail/config-v1.1.xml?emailaddress={address}"))
            .await
            .assert_not_found();
    }
}

#[laravel::test(app = mail_app)]
async fn outlook_gets_imap_and_smtp_for_the_address_it_asks_about(app: Application) {
    serve_domain(&app, "here.example").await;
    let response = app
        .post("/autodiscover/autodiscover.xml")
        .header("content-type", "text/xml")
        .body(OUTLOOK_REQUEST)
        .await;
    response.assert_ok();
    let xml = response.text();
    assert!(
        xml.contains("<Type>IMAP</Type><Server>mail.here.example</Server><Port>993</Port>"),
        "{xml}"
    );
    assert!(
        xml.contains("<LoginName>henry@here.example</LoginName>"),
        "{xml}"
    );
    app.post("/Autodiscover/Autodiscover.xml")
        .header("content-type", "text/xml")
        .body(OUTLOOK_REQUEST.replace("here.example", "other.example"))
        .await
        .assert_not_found();
    app.post("/autodiscover/autodiscover.xml")
        .header("content-type", "text/xml")
        .body("<Request/>")
        .await
        .assert_status(400);
}

#[laravel::test(app = support::app)]
async fn nothing_is_announced_while_the_mail_server_has_no_host_name(app: Application) {
    serve_domain(&app, "here.example").await;
    app.get("/mail/config-v1.1.xml?emailaddress=henry@here.example")
        .await
        .assert_not_found();
}
