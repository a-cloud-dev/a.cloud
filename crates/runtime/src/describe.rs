use std::{path::Path, process::ExitStatus, time::Duration};

use acloud_sandbox::{Budget, Completed, Failure, Job};
use serde::{Deserialize, Serialize};

use crate::{
    error::{Error, Result},
    inspect::inspect,
    limits::Limits,
    shape::{ComponentShape, InterfaceKind, InterfaceShape, incompatible},
};

pub const DESCRIBE: &str = "describe";
const REFUSED: &str = "refused";
const TOO_LARGE: &str = "component exceeds the byte limit";
const NOT_FINISHED: &str = "the app could not be examined to the end";

const BUDGET: Budget = Budget {
    timeout: Duration::from_mins(1),
    max_output_bytes: 4 * 1024 * 1024,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescribedInterface {
    pub name: String,
    pub kind: InterfaceKind,
    functions: Vec<String>,
}

impl DescribedInterface {
    pub fn function_names(&self) -> impl Iterator<Item = &str> {
        self.functions.iter().map(String::as_str)
    }
}

impl From<&InterfaceShape> for DescribedInterface {
    fn from(shape: &InterfaceShape) -> Self {
        Self {
            name: shape.name.clone(),
            kind: shape.kind,
            functions: shape.function_names().map(str::to_owned).collect(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Description {
    pub imports: Vec<DescribedInterface>,
    pub exports: Vec<DescribedInterface>,
}

impl From<&ComponentShape> for Description {
    fn from(shape: &ComponentShape) -> Self {
        Self {
            imports: shape.imports.iter().map(Into::into).collect(),
            exports: shape.exports.iter().map(Into::into).collect(),
        }
    }
}

enum Answer {
    Described(Description),
    Refused(String),
    Unusable(String),
}

pub async fn describe(program: &Path, component: &[u8]) -> Result<Description> {
    match asked(program, component).await {
        Answer::Described(description) => Ok(description),
        Answer::Refused(reason) => Err(incompatible(reason)),
        Answer::Unusable(reason) => {
            tracing::warn!(%reason, "an app is examined inside the server");
            described_here(component.to_vec()).await
        }
    }
}

async fn asked(program: &Path, component: &[u8]) -> Answer {
    let job = Job {
        arguments: vec![DESCRIBE.to_owned()],
        prefix: component.to_vec(),
        input: None,
    };
    match acloud_sandbox::run(program, job, &BUDGET).await {
        Ok(done) => answer(&done),
        Err(acloud_sandbox::Error::TimedOut) => Answer::Refused(NOT_FINISHED.to_owned()),
        Err(error) => Answer::Unusable(error.to_string()),
    }
}

fn answer(done: &Completed) -> Answer {
    if done.status.success() {
        return serde_json::from_slice(&done.stdout).map_or_else(
            |error| Answer::Unusable(error.to_string()),
            Answer::Described,
        );
    }
    let errors = String::from_utf8_lossy(&done.stderr);
    match acloud_sandbox::parse_failure(&errors) {
        Some((REFUSED, reason)) => Answer::Refused(reason.to_owned()),
        _ if was_ended(done.status) => Answer::Refused(NOT_FINISHED.to_owned()),
        _ => {
            let line = acloud_sandbox::first_line(&errors);
            Answer::Unusable(format!("{}: {line}", done.status))
        }
    }
}

fn was_ended(status: ExitStatus) -> bool {
    status.code().is_none()
}

async fn described_here(component: Vec<u8>) -> Result<Description> {
    tokio::task::spawn_blocking(move || inspect(&component, &Limits::default()))
        .await
        .map_err(|_| incompatible(NOT_FINISHED))?
        .map(|shape| Description::from(&shape))
}

pub fn describe_package(limits: &Limits) -> Result<Vec<u8>, Failure> {
    let failure = |code, message: String| Failure { code, message };
    let package = acloud_sandbox::read_limited(limits.max_component_bytes as u64)
        .map_err(|error| failure("io", error.to_string()))?
        .ok_or_else(|| failure(REFUSED, TOO_LARGE.to_owned()))?;
    let shape = inspect(&package, limits).map_err(|error| failure(REFUSED, reason(&error)))?;
    serde_json::to_vec(&Description::from(&shape)).map_err(|error| failure("io", error.to_string()))
}

fn reason(error: &Error) -> String {
    let text = match error {
        Error::Incompatible(reason) => reason.clone(),
        other => other.to_string(),
    };
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
