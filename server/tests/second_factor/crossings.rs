use std::time::Duration;

use acloud_core::identity::Step;
use acloud_core::testing::aging::{hold_recovery_codes, somebody_waits_for_a_row};
use app::identity::challenge::{PendingLogin, PendingSso};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use webauthn_authenticator_rs::WebauthnAuthenticator;
use webauthn_authenticator_rs::softpasskey::SoftPasskey;

use crate::second_factor::helpers::{cloud, enrol, password_login};
use crate::second_factor::passkeys::{origin, register};
use crate::support;

const SIGN_IN: &str = "/login/passkey";
const SECOND_FACTOR: &str = "/login/challenge/passkey";
const CONFIRMATION: &str = "/account/security/confirm/passkey";
const REFUSED: u16 = 422;

struct Person {
    app: Application,
    id: i64,
    passkey: SoftPasskey,
    signed_in: TestResponse,
}

impl Person {
    async fn new(app: Application) -> Self {
        let account = support::member(&app, "alice", false).await;
        let mut passkey = SoftPasskey::new(true);
        let session = password_login(&app, "alice").await;
        let signed_in = register(&app, &session, &mut passkey, "Laptop").await;
        Self {
            app,
            id: account.user.id,
            passkey,
            signed_in,
        }
    }

    async fn waiting(&self, pending: &PendingLogin) {
        let cloud = cloud(&self.app).await;
        let steps = &cloud.identity.steps;
        let session = support::session_of(&self.signed_in);
        let begun = steps.begin(Step::SecondFactor, &session, Some(self.id), pending);
        begun.await.expect("a begun sign-in");
    }

    async fn answer(&mut self, asked: &str, given: &str) -> u16 {
        let pending = PendingLogin::new(self.id, false, "password");
        self.waiting(&pending).await;
        let options = self
            .app
            .post(format!("{asked}/options"))
            .with_cookies_from(&self.signed_in)
            .json(json!({"login": "alice"}))
            .await;
        options.assert_ok();
        let challenge = serde_json::from_value(options.json()).expect("options");
        let assertion = self
            .passkey
            .do_authentication(origin(), challenge)
            .expect("assertion");
        let answer = self
            .app
            .post(given)
            .with_cookies_from(&options)
            .json(&assertion)
            .await;
        let status = answer.status().as_u16();
        if status != REFUSED {
            self.signed_in = answer;
        }
        status
    }
}

#[laravel::test(app = support::app)]
async fn an_answer_of_a_passkey_counts_only_for_what_it_was_asked_for(app: Application) {
    let mut alice = Person::new(app).await;
    for asked in [SIGN_IN, SECOND_FACTOR] {
        for given in [SIGN_IN, SECOND_FACTOR, CONFIRMATION] {
            let status = alice.answer(asked, given).await;
            assert_eq!(
                status == REFUSED,
                asked != given,
                "{asked} {given} {status}"
            );
        }
    }
    for given in [SIGN_IN, SECOND_FACTOR, CONFIRMATION] {
        let status = alice.answer(CONFIRMATION, given).await;
        assert_eq!(status == REFUSED, given != CONFIRMATION, "{given} {status}");
    }
}

#[laravel::test(app = support::app)]
async fn a_logout_at_the_provider_ends_a_sign_in_that_waits_for_the_second_factor(
    app: Application,
) {
    let alice = Person::new(app).await;
    let mut pending = PendingLogin::new(alice.id, false, "sso:keycloak");
    pending.sso = Some(PendingSso {
        provider_id: 1,
        issuer: "https://issuer.example".to_owned(),
        subject: "alice-there".to_owned(),
        provider_sid: Some("there".to_owned()),
        id_token_sealed: None,
    });
    alice.waiting(&pending).await;

    let cloud = cloud(&alice.app).await;
    let sessions = &cloud.identity.sessions;
    let ended = sessions.end_for_subject("https://issuer.example", None, Some("there"));
    assert_eq!(ended.await.expect("ended"), 0);

    let left: Option<Value> = cloud
        .identity
        .steps
        .read(Step::SecondFactor, &support::session_of(&alice.signed_in))
        .await
        .expect("steps");
    assert_eq!(left, None);
}

#[laravel::test(app = support::app)]
async fn the_second_factor_of_one_account_never_lets_into_another(app: Application) {
    let anns = support::member(&app, "ann", false).await;
    let bens = support::member(&app, "ben", false).await;
    let ann = enrol(&app, &anns).await;
    enrol(&app, &bens).await;
    let cloud = cloud(&app).await;
    let waiting = password_login(&app, "ann").await;

    let codes = hold_recovery_codes(&cloud.db, anns.user.id).await;
    let codes = codes.expect("held codes");
    let answer = app
        .post("/login/challenge")
        .with_cookies_from(&waiting)
        .form([("code", ann.codes[0].as_str())]);
    let meanwhile = async {
        while !somebody_waits_for_a_row(&cloud.db).await.expect("waits") {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let other = app
            .post("/login")
            .with_cookies_from(&waiting)
            .form([("login", "ben"), ("password", support::PASSWORD)])
            .await;
        other.assert_redirect_to("/login/challenge");
        codes.rollback().await.expect("released codes");
    };
    let (answer, ()) = tokio::join!(answer.into_future(), meanwhile);

    answer.assert_guest();
    answer.assert_redirect_to("/login");
    let left: Option<Value> = cloud
        .identity
        .steps
        .read(Step::SecondFactor, &support::session_of(&waiting))
        .await
        .expect("steps");
    assert_eq!(left.expect("a waiting sign-in")["user_id"], bens.user.id);
}
