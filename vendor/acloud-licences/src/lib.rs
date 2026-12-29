mod cargo;
mod include;
mod list;
mod npm;
mod render;
mod terms;
mod texts;

pub use list::{Built, List, Open};
pub use render::render;
pub use terms::unfit;

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Data,
    Rust,
    Npm,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub kind: Kind,
    pub licence: String,
    pub source: String,
    pub texts: Vec<String>,
    pub open: Option<String>,
    pub held: Option<String>,
}

impl Package {
    pub fn label(&self) -> String {
        format!("{} {}", self.name, self.version).trim().to_owned()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem(pub String);

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Problem {}

pub type Result<T> = std::result::Result<T, Problem>;

pub struct Program<'a> {
    pub root: &'a Path,
    pub arguments: &'a [&'a str],
    pub targets: &'a [&'a str],
}

pub struct Shipped<'a> {
    pub programs: &'a [Program<'a>],
    pub page: Option<PathBuf>,
    pub page_tools: &'a [&'a str],
    pub data: &'a [&'a str],
}

pub fn collect(shipped: &Shipped<'_>, list: &List) -> Result<Vec<Package>> {
    let mut missing = Vec::new();
    let mut packages: BTreeSet<Package> = BTreeSet::new();
    packages.extend(cargo::packages(shipped.programs, list, &mut missing)?);
    if let Some(page) = &shipped.page {
        packages.extend(npm::packages(page, shipped.page_tools, list, &mut missing)?);
    }
    let data = list.data(shipped.data, &packages)?;
    packages.extend(data);
    if missing.is_empty() {
        return Ok(packages.into_iter().collect());
    }
    missing.sort();
    missing.dedup();
    Err(Problem(format!(
        "no licence text for: {}. Take the text from the package or its repository and add it to the list, never write one yourself",
        missing.join(", ")
    )))
}
