pub mod audit;
pub mod challenge;
pub mod confirm;
pub mod guard;
pub mod login;
pub mod oidc;
pub mod ssrf;
pub mod steps;
pub mod totp;
pub mod trail;
pub mod vault;
pub mod webauthn;

use laravel::container::Registrar;

use self::oidc::Oidc;
use self::ssrf::NetworkPolicy;
use crate::config::IdentityConfig;

pub fn register(app: &mut Registrar) {
    app.singleton(async |app| {
        let config = app.config().section::<IdentityConfig>();
        Ok(Oidc::new(NetworkPolicy {
            allow_private: config.allow_private_networks,
        }))
    });
}
