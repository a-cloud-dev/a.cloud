use crate::collections::Collections;
use crate::notifications::Notifications;

#[derive(Clone)]
pub struct Calendars {
    pub(super) collections: Collections,
    pub(super) notifications: Notifications,
}

impl Calendars {
    pub const fn new(collections: Collections, notifications: Notifications) -> Self {
        Self {
            collections,
            notifications,
        }
    }
}
