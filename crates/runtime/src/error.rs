use crate::platform::FaultKind;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("denied: {0}")]
    Denied(String),
    #[error("overloaded: {0}")]
    Overloaded(Limit),
    #[error("deadline exceeded")]
    Deadline,
    #[error("budget exhausted: {0}")]
    Budget(Resource),
    #[error("guest trapped: {0}")]
    Trap(String),
    #[error("unavailable: {0}")]
    Unavailable(String),
    #[error("unavailable: the app is not there")]
    Absent,
    #[error("incompatible: {0}")]
    Incompatible(String),
    #[error("incompatible: {0}")]
    Outdated(String),
    #[error("incompatible: {plugin}: {reason}")]
    NeedsUpdate { plugin: String, reason: String },
    #[error("not now: {0}")]
    NotNow(String),
    #[error("cancelled")]
    Cancelled,
    #[error("platform call refused: {0}")]
    Refused(FaultKind),
    #[error("a transaction is open, calls to other plugins are refused")]
    TransactionOpen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Global,
    Tenant,
    Plugin,
    PluginMemory,
    Memory,
    Queue,
    Parts,
    PartMemory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    Fuel,
    Memory,
    CallDepth,
    Hops,
    PlatformCalls,
    ValueSize,
}

impl std::fmt::Display for Limit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Global => "global concurrent calls",
            Self::Tenant => "tenant concurrent calls",
            Self::Plugin => "plugin concurrent calls",
            Self::PluginMemory => "memory of all calls of one plugin",
            Self::Memory => "memory of all calls",
            Self::Queue => "waiting calls",
            Self::PartMemory => {
                "the apps that keep connections use all the memory set aside for them, \
                 switch one of them off"
            }
            Self::Parts => "too many plugins with connections are running",
        })
    }
}

impl std::fmt::Display for Resource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Fuel => "fuel",
            Self::Memory => "memory",
            Self::CallDepth => "call depth",
            Self::Hops => "calls to other plugins",
            Self::PlatformCalls => "calls to the platform",
            Self::ValueSize => "value size",
        })
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
