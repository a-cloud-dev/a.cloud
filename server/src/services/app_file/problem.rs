use std::collections::BTreeMap;

use acloud_api::{ManagePlanView, ManageProblem, PlannedPart};
use acloud_apps::ComponentError;
use acloud_base::Refused;
use acloud_catalog::{PackageError, PlanError};
use acloud_rights::Error as CapabilityError;
use acloud_runtime::Error as EngineError;
use laravel::prelude::*;

use crate::http::Failure;
use crate::http::handlers::admin_component_views::runtime_failure;
use crate::services::component_runtime::RuntimeFailure;

const TOO_MANY_VALUES: &str = "Ten values for a secret were not the stored one. For up to an hour \
     none is compared, not even the right one. A key with apps:approve can go on.";
const NEEDS_APPROVAL: &str = "needs_approval";

const BY_THE_AUTHOR: [&str; 3] = ["other_author", "former_author", "left_by_other_author"];

pub(crate) enum Problem {
    Told(u16, Box<ManageProblem>),
    Other(Failure),
}

impl Problem {
    fn told(status: u16, code: &str, sentence: impl Into<String>) -> Self {
        Self::Told(
            status,
            Box::new(ManageProblem {
                code: code.to_owned(),
                sentence: sentence.into(),
                parts: BTreeMap::new(),
                problems: Vec::new(),
            }),
        )
    }

    pub(crate) fn wrong(problems: Vec<String>) -> Self {
        Self::Told(
            422,
            Box::new(ManageProblem {
                code: "wrong".to_owned(),
                sentence: problems.join(" "),
                parts: BTreeMap::new(),
                problems,
            }),
        )
    }

    pub(crate) fn changed() -> Self {
        Self::told(
            409,
            "changed",
            "Something changed since the plan. Look at a new plan first.",
        )
    }

    pub(super) fn with_everything_new(self, view: &ManagePlanView) -> Self {
        let Self::Told(status, mut problem) = self else {
            return self;
        };
        if problem.code != NEEDS_APPROVAL {
            return Self::Told(status, problem);
        }
        let sources = view.sources.iter().filter(|one| one.is_newly_trusted);
        let sources = sources.map(|one| format!("{}: its apps may run here", one.id));
        let new = view.apps.iter().flat_map(|app| {
            let new = app
                .changes
                .iter()
                .filter(|change| change.widens && change.part != PlannedPart::Pool);
            new.map(|change| format!("{}: {}", app.name, change.says))
        });
        let new: Vec<String> = sources.chain(new).collect();
        if !new.is_empty() {
            "This key may not give apps more rights (it lacks apps:approve). \
             An administrator has to allow this first:"
                .clone_into(&mut problem.sentence);
            problem.problems = new;
        }
        Self::Told(status, problem)
    }

    pub(super) fn with_skipped(self, skipped: &[String]) -> Self {
        match self {
            Self::Told(status, mut problem) if BY_THE_AUTHOR.contains(&problem.code.as_str()) => {
                problem.problems.extend_from_slice(skipped);
                Self::Told(status, problem)
            }
            other => other,
        }
    }

    fn with_sources_left(self, sources: &[String]) -> Self {
        let left = format!(
            "The apps were not changed, but these sources of apps and the trust in them stay: {}. \
             An administrator can take the trust away under Administration, App sources.",
            sources.join(", ")
        );
        match self {
            Self::Told(status, mut problem) => {
                if problem.problems.is_empty() {
                    problem.problems.push(problem.sentence.clone());
                }
                problem.sentence = format!("{} {left}", problem.sentence);
                problem.problems.push(left);
                Self::Told(status, problem)
            }
            Self::Other(failure) => {
                tracing::error!(?failure, "a set of apps could not be changed");
                Self::told(500, "failed", format!("The change failed. {left}"))
            }
        }
    }

    fn refused(refused: Refused) -> Self {
        let parts = refused.parts.into_iter();
        Self::Told(
            409,
            Box::new(ManageProblem {
                code: refused.code.to_owned(),
                parts: parts
                    .map(|(part, value)| (part.to_owned(), value))
                    .collect(),
                sentence: refused.sentence,
                problems: Vec::new(),
            }),
        )
    }

    pub(crate) fn into_response(self) -> Result<Response, Failure> {
        match self {
            Self::Told(status, problem) => {
                let status = StatusCode::from_u16(status).unwrap_or(StatusCode::CONFLICT);
                Ok((status, Json(*problem)).into_response())
            }
            Self::Other(failure) => Err(failure),
        }
    }
}

impl From<acloud_base::Error> for Problem {
    fn from(error: acloud_base::Error) -> Self {
        match error {
            acloud_base::Error::Forbidden => {
                Self::told(403, "forbidden", "This key may not do that.")
            }
            acloud_base::Error::Invalid { field, reason } => {
                Self::told(422, "wrong", format!("{field}: {reason}"))
            }
            acloud_base::Error::NotFound => Self::told(404, "unknown", "There is no such thing."),
            acloud_base::Error::Throttled => Self::told(429, "throttled", TOO_MANY_VALUES),
            other => Self::Other(other.into()),
        }
    }
}

impl From<ComponentError> for Problem {
    fn from(error: ComponentError) -> Self {
        if let Some(refused) = error.refused() {
            return Self::refused(refused);
        }
        match error {
            ComponentError::Core(error) => error.into(),
            ComponentError::Conflict { .. } => Self::changed(),
            busy @ ComponentError::SetIsBusy => Self::told(409, "busy", busy.to_string()),
            ended @ ComponentError::RunGivenUp => Self::told(409, "ended", ended.to_string()),
            other => Self::told(422, "wrong", other.to_string()),
        }
    }
}

impl From<CapabilityError> for Problem {
    fn from(error: CapabilityError) -> Self {
        match error {
            CapabilityError::Refused(refused) => Self::refused(*refused),
            CapabilityError::Denied => acloud_base::Error::Forbidden.into(),
            CapabilityError::Invalid(reason)
            | CapabilityError::Conflict(reason)
            | CapabilityError::Limit(reason) => Self::told(422, "wrong", reason),
            other => Self::Other(runtime_failure(RuntimeFailure::Capability(other))),
        }
    }
}

impl From<RuntimeFailure> for Problem {
    fn from(error: RuntimeFailure) -> Self {
        match error {
            RuntimeFailure::Component(error) => error.into(),
            RuntimeFailure::Core(error) => error.into(),
            RuntimeFailure::Capability(error) => error.into(),
            RuntimeFailure::Prepare(
                error @ (EngineError::Incompatible(_)
                | EngineError::NeedsUpdate { .. }
                | EngineError::NotNow(_)),
            ) => Self::told(422, "wrong", error.to_string()),
            RuntimeFailure::SourcesStay { error, sources } => {
                Self::from(*error).with_sources_left(&sources)
            }
            other => Self::Other(runtime_failure(other)),
        }
    }
}

impl From<PlanError> for Problem {
    fn from(error: PlanError) -> Self {
        match error {
            PlanError::Wrong(problems) => Self::wrong(problems),
            PlanError::NotAllowed(sentence) => Self::told(403, "forbidden", sentence),
            PlanError::Core(error)
            | PlanError::Package(PackageError::Component(ComponentError::Core(error))) => {
                error.into()
            }
            PlanError::Package(PackageError::Component(error)) => error.into(),
            PlanError::Package(other) => Self::told(422, "wrong", other.to_string()),
        }
    }
}
