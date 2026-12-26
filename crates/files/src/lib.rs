pub mod archive;
pub mod blobs;
pub mod chosen;
pub mod delivery;
mod entry;
mod held;
pub mod history;
pub mod homes;
mod limits;
mod listing;
pub mod locks;
pub mod names;
mod pipeline;
pub mod places;
pub mod previews;
pub mod properties;
mod seen;
pub mod shares;
mod sql;
pub mod suggestions;
pub mod teams;
#[cfg(feature = "testing")]
pub mod testing;
mod trash;
pub mod uploads;
pub mod versions;
mod write;

pub use entry::{Crumb, Entry, Node, Permissions, Person};
pub use limits::no_room;
pub use listing::{
    Age, By, Counts, Kind, Of, Search, Timeline, Usage, View, Which, Within, counts, find, list,
    paths, readers, room, select, usage, whole,
};
pub use trash::{empty_my_trash, purge, restore, trash};
pub use write::{
    Clash, Condition, Draft, Put, Relocation, Target, To, Written, create_folders, put, relocate,
    set_my_stars, touch,
};

fn unmoved<A, T>(_: A) -> acloud_base::Result<T> {
    Err(acloud_base::Error::Busy)
}
