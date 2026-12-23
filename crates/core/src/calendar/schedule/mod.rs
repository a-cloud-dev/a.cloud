mod address;
mod compare;
mod deliver;
mod inbox;
mod notify;
mod prepare;

pub use address::{key_of, keys_of_user, of_user, of_username};
pub use inbox::Message;

#[derive(Clone, Debug)]
pub enum Delivery {
    Request {
        to: i64,
        uid: String,
        data: String,
        is_new: bool,
        who: String,
    },
    Cancel {
        to: i64,
        uid: String,
        data: String,
        who: String,
    },
    Reply {
        organizer: i64,
        from_keys: Vec<String>,
        uid: String,
        status: String,
        title: String,
        who: String,
    },
}

#[derive(Clone, Debug)]
pub struct Prepared {
    pub text: Option<String>,
    pub deliveries: Vec<Delivery>,
    pub not_notified: Vec<String>,
}
