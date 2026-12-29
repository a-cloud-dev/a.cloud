pub mod audit;
pub mod challenge;
pub mod confirm;
pub mod guard;
pub mod known_browser;
pub mod login;
pub mod qr;
pub mod shared;
pub mod steps;
pub mod totp;
pub mod trail;
pub mod vault;
pub mod webauthn;

use acloud_outbound::Policy;
use acloud_sso::Oidc;
use laravel::container::Registrar;

use crate::config::IdentityConfig;

pub fn register(app: &mut Registrar) {
    app.singleton(async |app| {
        let config = app.config().section::<IdentityConfig>();
        let policy = if config.allow_private_networks {
            Policy::chosen_by_an_administrator()
        } else {
            Policy::public()
        };
        Ok(Oidc::new(policy)?)
    });
}
