use std::{path::Path, time::Duration};

use acloud_sandbox::{Budget, Failure};
use serde::{Deserialize, Serialize};

use crate::{
    error::{Error, Result},
    helper::{self, Ended, NEEDS_MEMORY, REFUSED},
    inspect::inspect,
    limits::Limits,
    shape::{ComponentShape, InterfaceKind, InterfaceShape, incompatible},
};

pub const DESCRIBE: &str = "describe";
const EXCEEDS: &str = "component exceeds the byte limit";
const BUSY: &str =
    "the app could not be examined in time because the server is busy, try again later";
const STOPPED: &str = "the examination of the app stopped";

const BUDGET: Budget = Budget {
    timeout: Duration::from_mins(2),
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

pub async fn describe(program: &Path, component: &[u8]) -> Result<Description> {
    let asked = helper::run(program, vec![DESCRIBE.to_owned()], component, &BUDGET).await;
    let unable = match asked {
        Ended::Refused(reason) => return Err(incompatible(reason)),
        Ended::OutOfMemory => return Err(Error::NotNow(NEEDS_MEMORY.to_owned())),
        Ended::NotNow => return Err(Error::NotNow(BUSY.to_owned())),
        Ended::Unable(reason) => reason,
        Ended::Done(answer) => match serde_json::from_slice(&answer) {
            Ok(description) => return Ok(description),
            Err(error) => error.to_string(),
        },
    };
    tracing::warn!(reason = %unable, "an app is examined inside the server");
    described_here(component.to_vec()).await
}

async fn described_here(component: Vec<u8>) -> Result<Description> {
    tokio::task::spawn_blocking(move || inspect(&component, &Limits::default()))
        .await
        .map_err(|_| incompatible(STOPPED))?
        .map(|shape| Description::from(&shape))
}

pub fn describe_package(limits: &Limits) -> Result<Vec<u8>, Failure> {
    let failure = |code, message: String| Failure { code, message };
    let package = acloud_sandbox::read_limited(limits.max_component_bytes as u64)
        .map_err(|error| failure("io", error.to_string()))?
        .ok_or_else(|| failure(REFUSED, EXCEEDS.to_owned()))?;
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
