use acloud_base::Db;
use acloud_files::blobs::Blobs;
use acloud_plugins::RegistryClient;
use acloud_runtime::HostInterfaces;
use acloud_store::SecretVault;

mod admission;
mod agreed;
mod arrival;
mod catalog;
mod choice;
mod connections;
mod earlier;
mod events;
mod examined;
mod meaning;
mod newest;
mod offer;
mod order;
mod outgoing;
mod package;
mod page;
mod permissions;
mod provides;
mod settings;
mod sources;
mod standing;
mod stored;
mod sync;
mod token;
mod turned_off;
mod views;
mod wanted;

pub use admission::PackageError;
pub use agreed::{Answer, agreed};
pub use arrival::Arrival;
pub use catalog::{App, Catalog, Seen, manifest_of};
pub use choice::Offered;
pub use earlier::{earlier, versions};
pub use events::{name_of, subscriptions};
pub use examined::Examined;
pub use offer::{offer, unavailable};
pub use order::order;
pub use outgoing::outgoing_permissions;
#[cfg(feature = "testing")]
pub use package::admit;
pub use package::{LICENCES, Package, fetch};
pub use permissions::{installed_permissions, signing_capability};
pub use settings::checked_setting;
pub use sources::{NewSource, add_source, read_due_sources, sources, sync_source};
pub use standing::Standing;
pub use stored::Intact;
pub use sync::SourceError;
pub use token::{forget_token, set_token};
pub use turned_off::turned_off;
pub use views::Filter;
pub use wanted::{
    PlanError, Planned, changed_settings, manifest_of_version, offered_settings, plan_set, present,
    wanted_settings,
};

#[derive(Default)]
pub struct HostSide {
    pub interfaces: HostInterfaces,
    pub page_head: &'static str,
    pub examined: Examined,
    pub intact: Intact,
}

pub struct At<'a> {
    pub db: &'a Db,
    pub blobs: &'a Blobs,
    pub client: &'a RegistryClient,
    pub vault: &'a dyn SecretVault,
    pub host: &'a HostSide,
    pub kept_ports: [u16; 2],
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    #[test]
    fn every_field_of_a_package_says_whether_it_lets_an_app_do_more() {
        let decided = acloud_apps::WIDENS.map(|(field, _)| field);
        let known = acloud_plugins::manifest::KEYS;

        assert_eq!(BTreeSet::from(decided), BTreeSet::from(known));
    }
}
