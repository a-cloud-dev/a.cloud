use acloud_base::Db;
use acloud_files::blobs::Blobs;
use acloud_plugins::RegistryClient;
use acloud_runtime::HostInterfaces;

pub(crate) mod agreed;
pub(crate) mod catalog;
pub(crate) mod connections;
pub(crate) mod earlier;
pub(crate) mod events;
mod meaning;
pub(crate) mod offer;
pub(crate) mod order;
pub(crate) mod outgoing;
pub(crate) mod package;
mod page;
pub(crate) mod settings;
pub(crate) mod sources;
pub(crate) mod standing;
pub(crate) mod sync;
pub(crate) mod turned_off;
pub(crate) mod views;

#[derive(Default)]
pub(crate) struct HostSide {
    pub(crate) interfaces: HostInterfaces,
    pub(crate) page_head: &'static str,
}

pub(crate) struct At<'a> {
    pub(crate) db: &'a Db,
    pub(crate) blobs: &'a Blobs,
    pub(crate) client: &'a RegistryClient,
    pub(crate) host: &'a HostSide,
    pub(crate) kept_ports: [u16; 2],
}
