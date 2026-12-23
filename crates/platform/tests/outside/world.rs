use std::fmt;
use std::time::Duration;

pub struct NotBuilt(&'static str);

impl fmt::Debug for NotBuilt {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "not built yet: {}", self.0)
    }
}

pub type Built<T> = Result<T, NotBuilt>;

#[derive(Clone, Copy)]
pub enum Gone {
    PluginSwitchedOff,
    PluginRemoved,
    RightWithdrawn,
}

pub const EVERY_WITHDRAWAL: [Gone; 3] = [
    Gone::PluginSwitchedOff,
    Gone::PluginRemoved,
    Gone::RightWithdrawn,
];

pub struct Hook {
    pub url: String,
    pub secret: String,
}

#[derive(Debug, PartialEq)]
pub struct Delivery {
    pub about: String,
    pub body: String,
}

pub struct Sent<'a> {
    pub url: &'a str,
    pub header: Option<(&'a str, &'a str)>,
    pub body: &'a [u8],
    pub from: &'a str,
}

#[derive(Debug, PartialEq)]
pub enum Refusal {
    Denied,
    Invalid,
}

pub struct Entry<'a> {
    pub name: &'a str,
    pub host: &'a str,
    pub in_my_network: bool,
}

pub struct World;

impl World {
    pub fn new() -> Built<Self> {
        Err(NotBuilt("a plugin with [webhooks] and [servers]"))
    }

    pub fn open_hook(&self, _name: &str, _about: &str) -> Built<Hook> {
        Err(NotBuilt("webhooks::open"))
    }

    pub fn close_hook(&self, _name: &str, _about: &str) -> Built<()> {
        Err(NotBuilt("webhooks::close"))
    }

    pub fn signed(&self, _secret: &str, _body: &[u8]) -> Built<String> {
        Err(NotBuilt("the sender's signature"))
    }

    pub fn post(&self, _sent: Sent<'_>) -> Built<u16> {
        Err(NotBuilt("POST /hooks/{plugin}/{key}"))
    }

    pub fn post_slowly(&self, _url: &str, _pause: Duration) -> Built<u16> {
        Err(NotBuilt("the time limit of a hook"))
    }

    pub fn delivered(&self) -> Built<Vec<Delivery>> {
        Err(NotBuilt("the handler of a hook"))
    }

    pub fn wait(&self, _time: Duration) -> Built<()> {
        Err(NotBuilt("a clock for the replay window"))
    }

    pub fn take_away(&self, _how: Gone) -> Built<()> {
        Err(NotBuilt("withdrawal"))
    }

    pub fn approve(&self, _entry: Entry<'_>) -> Built<()> {
        Err(NotBuilt("an administrator adds a server"))
    }

    pub fn plugin_approves(&self, _entry: Entry<'_>) -> Built<Result<(), Refusal>> {
        Err(NotBuilt("no function of a plugin adds a server"))
    }

    pub fn resolves(&self, _host: &str, _addresses: &[&str]) -> Built<()> {
        Err(NotBuilt("names of the test network"))
    }

    pub fn servers(&self, _name: &str) -> Built<Vec<String>> {
        Err(NotBuilt("servers::list"))
    }

    pub fn keep_secret(&self, _name: &str, _value: &str, _host: &str) -> Built<()> {
        Err(NotBuilt("secrets::set for a server"))
    }

    pub fn fetch(&self, _url: &str, _bearer: Option<&str>) -> Built<Result<u16, Refusal>> {
        Err(NotBuilt("fetch to an approved server"))
    }

    pub fn redirects(&self, _from: &str, _to: &str) -> Built<()> {
        Err(NotBuilt("a server of the test network"))
    }

    pub fn requests_seen(&self) -> Built<Vec<String>> {
        Err(NotBuilt("a server of the test network"))
    }

    pub fn sign_jwt(&self, _name: &str, _lifetime: Duration) -> Built<Result<String, Refusal>> {
        Err(NotBuilt("secrets::sign_jwt"))
    }
}
