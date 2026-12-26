use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::switch::closed_while_off;

pub struct NextcloudServiceProvider;

impl ServiceProvider for NextcloudServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.middleware().append(closed_while_off);
    }
}
