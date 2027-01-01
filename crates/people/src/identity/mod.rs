mod devices;
mod factors;
mod notices;
mod passkeys;
mod policy;
mod providers;
mod recovery;
mod session_key;
mod sso;
mod sso_groups;
mod sso_sync;
mod sso_users;
mod steps;

use sqlx::PgPool;

pub use crate::guesses::{Admission, Guesses, Place};
pub use crate::sessions::{
    ConnectedApp, Listed, LoginSession, LoginSessions, NewLoginSession, SessionEnd, SsoSession,
    mark_of,
};
pub use devices::Devices;
pub(crate) use factors::lift_code_pause;
pub use factors::{Factors, Guess, TotpState};
pub use notices::{Notice, Notices, forget_notices};
pub use passkeys::{PasskeyRow, Passkeys};
pub use policy::{Policy, TwoFactorPolicy, second_factor_applies};
pub use providers::{Provider, ProviderForm, Providers, SecretChange};
pub use recovery::RECOVERY_CODE_COUNT;
pub use session_key::{SessionKey, sessions_standing};
pub use sso::{Denial, LinkedIdentity, Links, Resolution, SsoClaims, Told};
pub use steps::{Step, Steps};

#[derive(Clone)]
pub struct Identity {
    pub providers: Providers,
    pub links: Links,
    pub factors: Factors,
    pub passkeys: Passkeys,
    pub sessions: LoginSessions,
    pub steps: Steps,
    pub devices: Devices,
    pub guesses: Guesses,
    pub notices: Notices,
    pub policy: Policy,
}

impl Identity {
    pub fn new(db: PgPool, users: crate::users::Users) -> Self {
        Self {
            providers: Providers::new(db.clone()),
            links: Links::new(db.clone(), users),
            factors: Factors::new(db.clone()),
            passkeys: Passkeys::new(db.clone()),
            sessions: LoginSessions::new(db.clone()),
            steps: Steps::new(db.clone()),
            devices: Devices::new(db.clone()),
            guesses: Guesses::new(db.clone()),
            notices: Notices::new(db.clone()),
            policy: Policy::new(db),
        }
    }
}
