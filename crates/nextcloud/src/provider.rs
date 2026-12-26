use acloud_core::Cloud;
use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::avatars::Avatars;
use crate::guard::AppPasswords;
use crate::switch::closed_while_off;
use crate::{errors, routes};

pub struct NextcloudServiceProvider;

impl ServiceProvider for NextcloudServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(async |_| Ok(Avatars::new()));
        app.singleton(async |app| Ok(AppPasswords::new(app.resolve::<Cloud>().await?)));
        app.middleware().append(closed_while_off);
        app.routing().routes(routes::routes);
        errors::configure(app.errors());
    }
}
