use std::net::SocketAddr;

use wasmtime::component::{ComponentType, Lift, Lower};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Target {
    pub name: String,
    pub host: String,
    pub port: u16,
}

pub struct Route {
    pub addresses: Vec<SocketAddr>,
    pub server_name: String,
}

#[derive(ComponentType, Lift, Lower, Clone, Copy, Debug, PartialEq, Eq)]
#[component(enum)]
#[repr(u8)]
pub enum Trust {
    #[component(name = "any")]
    Any,
    #[component(name = "verified")]
    Verified,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(variant)]
pub enum Failure {
    #[component(name = "denied")]
    Denied,
    #[component(name = "invalid")]
    Invalid,
    #[component(name = "missing")]
    Missing,
    #[component(name = "limit")]
    Limit,
    #[component(name = "unavailable")]
    Unavailable(String),
}

#[derive(ComponentType, Lift, Lower, Clone, Copy, Debug, PartialEq, Eq)]
#[component(enum)]
#[repr(u8)]
pub enum LookupKind {
    #[component(name = "addresses")]
    Addresses,
    #[component(name = "mx")]
    Mx,
    #[component(name = "txt")]
    Txt,
    #[component(name = "ptr")]
    Ptr,
    #[component(name = "tlsa")]
    Tlsa,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(record)]
pub struct Exchange {
    pub preference: u16,
    pub host: String,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(record)]
pub struct KeyRecord {
    pub usage: u8,
    pub selector: u8,
    pub matching: u8,
    pub data: Vec<u8>,
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(variant)]
pub enum Records {
    #[component(name = "names")]
    Names(Vec<String>),
    #[component(name = "exchanges")]
    Exchanges(Vec<Exchange>),
    #[component(name = "no-exchange")]
    NoExchange,
    #[component(name = "keys")]
    Keys(Vec<KeyRecord>),
}

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(record)]
pub struct Finding {
    pub records: Records,
    pub ttl: u32,
    #[component(name = "is-authentic")]
    pub is_authentic: bool,
}
