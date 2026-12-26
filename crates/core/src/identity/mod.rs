mod sso;
mod sso_groups;
mod sso_sync;
mod sso_users;

use sqlx::PgPool;

pub use acloud_people::identity::{
    Devices, Factors, Guess, Notice, Notices, PasskeyRow, Passkeys, Policy, Provider, ProviderForm,
    Providers, RECOVERY_CODE_COUNT, SecretChange, SessionKey, Step, Steps, TotpState,
    TwoFactorPolicy,
};
pub(crate) use acloud_people::identity::{second_factor_applies, sessions_standing};
pub(crate) use acloud_people::sessions::end_what_remembers;
pub use acloud_people::sessions::{
    ConnectedApp, Listed, LoginSession, LoginSessions, NewLoginSession, SessionEnd, SsoSession,
};
pub use sso::{Denial, LinkedIdentity, Links, Resolution, SsoClaims};

#[derive(Clone)]
pub struct Identity {
    pub providers: Providers,
    pub links: Links,
    pub factors: Factors,
    pub passkeys: Passkeys,
    pub sessions: LoginSessions,
    pub steps: Steps,
    pub devices: Devices,
    pub notices: Notices,
    pub policy: Policy,
}

impl Identity {
    pub(crate) fn new(db: PgPool, users: crate::users::Users) -> Self {
        Self {
            providers: Providers::new(db.clone()),
            links: Links::new(db.clone(), users),
            factors: Factors::new(db.clone()),
            passkeys: Passkeys::new(db.clone()),
            sessions: LoginSessions::new(db.clone()),
            steps: Steps::new(db.clone()),
            devices: Devices::new(db.clone()),
            notices: Notices::new(db.clone()),
            policy: Policy::new(db),
        }
    }
}
