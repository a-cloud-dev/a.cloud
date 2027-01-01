use std::collections::BTreeMap;

use acloud_base::Refused;

use super::index_age::IndexFault;
use super::resolve::ResolveError;
use super::stopped::{Stopped, WHOLE_APP};

#[derive(Debug, thiserror::Error)]
pub enum ComponentError {
    #[error(transparent)]
    Resolve(#[from] ResolveError),
    #[error("the scope is at revision {actual}, not {expected}")]
    Conflict { expected: i64, actual: i64 },
    #[error("{plugin} has no staged artifact {digest}")]
    UnknownArtifact { plugin: String, digest: String },
    #[error("generation {generation} is not retained")]
    UnknownGeneration { generation: i64 },
    #[error("{plugin} belongs to another signing authority")]
    ForeignPublisher { plugin: String },
    #[error(
        "Another publisher's app named {plugin} left its data here. Delete that data in the App Store first."
    )]
    LeftData { plugin: String },
    #[error("{plugin} is only updated from the registry it came from")]
    OtherSource { plugin: String },
    #[error("This version of {plugin} is not by the author of the installed app.")]
    OtherAuthor { plugin: String },
    #[error(
        "This version of {plugin} is signed with a former key of its author. Wait for a new version."
    )]
    FormerAuthor { plugin: String },
    #[error(
        "This version is not by the author of the app {plugin} whose data is still here. Delete that data in the App Store first."
    )]
    LeftByOtherAuthor { plugin: String },
    #[error("The registry withdrew this version of {plugin}.")]
    Withdrawn { plugin: String },
    #[error(transparent)]
    Index(#[from] IndexFault),
    #[error("component admission is no longer authorized")]
    AdmissionRefused,
    #[error("{plugin} already answers {claim}")]
    Claimed { claim: String, plugin: String },
    #[error("the artifact does not declare this")]
    NotDeclared,
    #[error("this version of a.cloud does not support the permission {capability}")]
    UnsupportedCapability { capability: String },
    #[error("port {port} is already used by {app}")]
    PortTaken { port: String, app: String },
    #[error("{name} is managed by {manager}. Change it in the file.")]
    Managed { name: String, manager: String },
    #[error("{name} is in the set {set} of the same manager.")]
    InSet { name: String, set: String },
    #[error(
        "{name} is installed, but not managed by this file. Take it in first, or leave it out."
    )]
    NotTaken { name: String },
    #[error("{name} was set up by hand. This key may not take over apps that are already set up.")]
    NeedsTakeover { name: String },
    #[error(
        "An administrator ended the management of {name} and must first allow it again on its page."
    )]
    NeedsAllowance { name: String },
    #[error(
        "An administrator took the trust in {name} away. Only an administrator can trust it again."
    )]
    Distrusted { name: String },
    #[error("{0}")]
    Stopped(Box<Stopped>),
    #[error("This key may not allow anything new. An administrator has to allow: {what}")]
    NeedsApproval { what: String },
    #[error(
        "An apply of this set is still running, or its server has just gone. Try again in a minute."
    )]
    SetIsBusy,
    #[error(
        "This apply was ended: an administrator stopped it, or its server did not answer for a while. No app was changed. Find out why first. Then whoever holds the key may plan and apply again."
    )]
    RunGivenUp,
    #[error(transparent)]
    Core(#[from] acloud_base::Error),
}

impl From<sqlx::Error> for ComponentError {
    fn from(error: sqlx::Error) -> Self {
        Self::Core(error.into())
    }
}

impl ComponentError {
    pub fn refused(&self) -> Option<Refused> {
        let (code, parts) = match self {
            Self::Managed { name, manager } => {
                ("managed", vec![("app", name), ("manager", manager)])
            }
            Self::InSet { name, set } => ("in_set", vec![("app", name), ("set", set)]),
            Self::NotTaken { name } => ("not_taken", vec![("app", name)]),
            Self::NeedsTakeover { name } => ("needs_takeover", vec![("app", name)]),
            Self::NeedsAllowance { name } => ("needs_allowance", vec![("app", name)]),
            Self::Distrusted { name } => ("distrusted", vec![("app", name)]),
            Self::NeedsApproval { what } => ("needs_approval", vec![("what", what)]),
            Self::OtherAuthor { plugin } => ("other_author", vec![("app", plugin)]),
            Self::FormerAuthor { plugin } => ("former_author", vec![("app", plugin)]),
            Self::LeftByOtherAuthor { plugin } => ("left_by_other_author", vec![("app", plugin)]),
            Self::Stopped(stopped) => {
                let code = if stopped.what == WHOLE_APP {
                    "stopped"
                } else {
                    "withdrawn"
                };
                let Stopped {
                    name,
                    what,
                    by,
                    why,
                    ..
                } = stopped.as_ref();
                (
                    code,
                    vec![("app", name), ("what", what), ("by", by), ("why", why)],
                )
            }
            _ => return None,
        };
        let mut parts: BTreeMap<_, _> = parts
            .into_iter()
            .map(|(part, value)| (part, value.clone()))
            .collect();
        if let Self::Stopped(stopped) = self {
            parts.insert("at", stopped.at.to_string());
        }
        Some(Refused {
            code,
            parts,
            sentence: self.to_string(),
        })
    }

    pub fn is_of_management(&self) -> bool {
        self.refused().is_some()
    }
}

impl From<ComponentError> for acloud_rights::Error {
    fn from(error: ComponentError) -> Self {
        match (error.refused(), error) {
            (Some(refused), _) => Self::Refused(Box::new(refused)),
            (None, ComponentError::Core(error)) => error.into(),
            (None, other) => Self::Conflict(other.to_string()),
        }
    }
}

impl From<ComponentError> for acloud_store::Error {
    fn from(error: ComponentError) -> Self {
        match (error.refused(), error) {
            (Some(refused), _) => Self::Refused(Box::new(refused)),
            (None, ComponentError::Core(error)) => Self::Base(error),
            (None, other) => Self::Conflict(other.to_string()),
        }
    }
}
