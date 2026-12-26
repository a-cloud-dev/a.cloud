pub mod authorization;
pub mod covering;

pub use acloud_rights::require as grant;
pub use acloud_rights::require::FREE_INTERFACES;
pub use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Principal, Result as CapabilityResult, audit,
    identity,
};
pub use authorization::{
    Accessible, AccessiblePage, Grantee, HeldRoom, HeldStream, LiveSubject, MAX_PAGE, MAX_PEOPLE,
    Member, PeopleAsked, PeoplePage, PersonActions, Resource, ResourceShare, Resources, RoomGuard,
    RoomRight, RoomRights, RoomStanding, StreamStanding, Watcher,
};
pub use identity::{Actor, ActorKind, Person};
