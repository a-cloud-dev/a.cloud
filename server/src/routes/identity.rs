use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    account_passkeys, account_sessions, account_totp, confirmations, notice_reads, passkey_logins,
    second_factors, sso_backchannel, sso_links, sso_logins,
};

const BEGUN_PER_MINUTE: u32 = 60;

pub fn guests(route: &mut Router) {
    let throttle = || Throttle::per_minute(BEGUN_PER_MINUTE).bucket("sign-in-begin");
    route
        .get("/auth/sso/{slug}/redirect", sso_logins::redirect)
        .middleware(throttle());
    route.get("/login/challenge", second_factors::show);
    route.post("/login/challenge", second_factors::store);
    route
        .post(
            "/login/challenge/passkey/options",
            passkey_logins::challenge_options,
        )
        .middleware(throttle());
    route.post("/login/challenge/passkey", passkey_logins::challenge_finish);
    route
        .post("/login/passkey/options", passkey_logins::login_options)
        .middleware(throttle());
    route.post("/login/passkey", passkey_logins::login_finish);
}

pub fn open(route: &mut Router) {
    route.get("/auth/sso/{slug}/callback", sso_logins::callback);
}

pub fn authenticated(route: &mut Router) {
    route.get("/account/sso/{slug}/link", sso_links::create);
    route.get("/account/sso/confirm", sso_links::show);
    route.post("/account/sso/confirm", sso_links::store);
    route.delete("/account/sso/confirm", sso_links::cancel);
    route.delete("/account/identities/{id}", sso_links::destroy);
    route.get("/account/sessions", account_sessions::index);
    route.delete("/account/sessions/{id}", account_sessions::destroy);
    route.delete("/account/sessions", account_sessions::destroy_others);
    route.delete("/account/apps", account_sessions::destroy_apps);
    route.post("/account/notices/read", notice_reads::store);
    route.post("/account/security/confirm", confirmations::store);
    route.post(
        "/account/security/confirm/passkey/options",
        confirmations::passkey_options,
    );
    route.post(
        "/account/security/confirm/passkey",
        confirmations::passkey_finish,
    );
    route.post("/account/security/totp", account_totp::store);
    route.put("/account/security/totp", account_totp::update);
    route.delete("/account/security/totp", account_totp::destroy);
    route.post("/account/security/recovery-codes", account_totp::regenerate);
    route.post(
        "/account/security/passkeys/options",
        account_passkeys::options,
    );
    route.post("/account/security/passkeys", account_passkeys::store);
    route.delete("/account/security/passkeys/{id}", account_passkeys::destroy);
}

pub fn stateless(route: &mut Router) {
    route.post(
        "/auth/sso/{slug}/backchannel-logout",
        sso_backchannel::store,
    );
}
