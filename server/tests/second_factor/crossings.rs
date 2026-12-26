use acloud_core::identity::Step;
use app::identity::challenge::{PendingLogin, PendingSso};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use webauthn_authenticator_rs::WebauthnAuthenticator;
use webauthn_authenticator_rs::softpasskey::SoftPasskey;

use crate::second_factor::helpers::{cloud, password_login};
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

    async fn waiting(&self, pending: &PendingLogin) -> String {
        let cloud = cloud(&self.app).await;
        let steps = &cloud.identity.steps;
        let begun = steps.begin(Step::SecondFactor, Some(self.id), pending);
        begun.await.expect("a begun sign-in")
    }

    async fn answer(&mut self, asked: &str, given: &str) -> u16 {
        let pending = PendingLogin::new(self.id, false, "password");
        let waiting = self.waiting(&pending).await;
        let options = self
            .app
            .post(format!("{asked}/options"))
            .with_cookies_from(&self.signed_in)
            .with_session(json!({"steps": {"second_factor": waiting}}))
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
    let waiting = alice.waiting(&pending).await;

    let cloud = cloud(&alice.app).await;
    let sessions = &cloud.identity.sessions;
    let ended = sessions.end_for_subject("https://issuer.example", None, Some("there"));
    assert_eq!(ended.await.expect("ended"), 0);

    let left: Option<Value> = cloud
        .identity
        .steps
        .read(Step::SecondFactor, &waiting)
        .await
        .expect("steps");
    assert_eq!(left, None);
}
