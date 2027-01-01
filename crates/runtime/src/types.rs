use std::fmt;

macro_rules! id {
    ($name:ident) => {
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub std::sync::Arc<str>);

        impl $name {
            pub fn new(value: impl Into<std::sync::Arc<str>>) -> Self {
                Self(value.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id!(PluginId);
id!(Digest);
id!(TenantId);
id!(Zone);
id!(Scope);

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GenerationId {
    name: std::sync::Arc<str>,
    number: Option<i64>,
}

impl GenerationId {
    pub fn new(value: impl Into<std::sync::Arc<str>>) -> Self {
        Self {
            name: value.into(),
            number: None,
        }
    }

    pub fn numbered(number: i64, sequence: u64) -> Self {
        Self {
            name: format!("{number}:{sequence}").into(),
            number: Some(number),
        }
    }

    pub fn number(&self) -> Option<i64> {
        self.number
    }

    pub fn as_str(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for GenerationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Identity {
    User(std::sync::Arc<str>),
    Service(std::sync::Arc<str>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Press {
    pub address: String,
    pub agent: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub scope: Scope,
    pub tenant: TenantId,
    pub zone: Zone,
    pub identity: Identity,
    pub read_only: bool,
    pub is_guest: bool,
    pub address: Option<std::net::IpAddr>,
    pub by_hand: Option<Press>,
    pub agent_key: Option<i64>,
    pub is_unattended: bool,
}
