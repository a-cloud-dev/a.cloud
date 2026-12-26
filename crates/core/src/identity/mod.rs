mod audit;
mod audit_export;
mod audit_search;
mod devices;
mod factors;
mod notices;
mod passkeys;
mod policy;
mod providers;
mod recovery;
mod session_key;
mod sessions;
mod sso;
mod sso_groups;
mod sso_sync;
mod sso_users;
mod steps;

use sqlx::PgPool;

pub use audit::{Audit, AuditEvent, NewAuditEvent, Outcome};
pub(crate) use audit::{record_audit_in, text_details};
pub use audit_search::AuditFilter;
pub use devices::Devices;
pub use factors::{Factors, Guess, TotpState};
pub use notices::{Notice, Notices};
pub use passkeys::{PasskeyRow, Passkeys};
pub use policy::{Policy, TwoFactorPolicy};
pub use providers::{Provider, ProviderForm, Providers, SecretChange};
pub use recovery::RECOVERY_CODE_COUNT;
pub use session_key::SessionKey;
pub(crate) use session_key::sessions_standing;
pub(crate) use sessions::end_what_remembers;
pub use sessions::{
    ConnectedApp, Listed, LoginSession, LoginSessions, NewLoginSession, SessionEnd, SsoSession,
};
pub use sso::{Denial, LinkedIdentity, Links, Resolution, SsoClaims};
pub use steps::{Step, Steps};

use crate::settings::Settings;

pub(crate) use policy::second_factor_applies;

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
    pub audit: Audit,
    pub policy: Policy,
}

impl Identity {
    pub(crate) fn new(db: PgPool, settings: Settings, users: crate::users::Users) -> Self {
        Self {
            providers: Providers::new(db.clone()),
            links: Links::new(db.clone(), users),
            factors: Factors::new(db.clone()),
            passkeys: Passkeys::new(db.clone()),
            sessions: LoginSessions::new(db.clone()),
            steps: Steps::new(db.clone()),
            devices: Devices::new(db.clone()),
            notices: Notices::new(db.clone()),
            audit: Audit::new(db.clone(), settings.clone()),
            policy: Policy::new(db, settings),
        }
    }
}
