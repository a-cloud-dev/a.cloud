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
id!(GenerationId);
id!(TenantId);
id!(Zone);
id!(Scope);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Identity {
    User(std::sync::Arc<str>),
    Service(std::sync::Arc<str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub scope: Scope,
    pub tenant: TenantId,
    pub zone: Zone,
    pub identity: Identity,
}
