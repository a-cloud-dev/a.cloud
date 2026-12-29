use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{Kind, Package, Problem, Result, include, texts};

const SHARED: &str = include_str!("../data/list.toml");
const NEEDS_NO_TEXT: &str = "CC0-1.0";
const WASM: &str = "wasm32-unknown-unknown";
const TEXTS: &[(&str, &str)] = &[
    (
        "Apache-2.0.txt",
        include_str!("../data/texts/Apache-2.0.txt"),
    ),
    (
        "LLVM-exception.txt",
        include_str!("../data/texts/LLVM-exception.txt"),
    ),
    ("MPL-2.0.txt", include_str!("../data/texts/MPL-2.0.txt")),
    (
        "adobe-glyph-list.txt",
        include_str!("../data/texts/adobe-glyph-list.txt"),
    ),
    (
        "alloc-stdlib.txt",
        include_str!("../data/texts/alloc-stdlib.txt"),
    ),
    (
        "compiler-builtins.txt",
        include_str!("../data/texts/compiler-builtins.txt"),
    ),
    (
        "nugine-simd.txt",
        include_str!("../data/texts/nugine-simd.txt"),
    ),
    (
        "onnxruntime-notices.txt",
        include_str!("../data/texts/onnxruntime-notices.txt"),
    ),
    ("pgvector.txt", include_str!("../data/texts/pgvector.txt")),
    (
        "prefetch-index.txt",
        include_str!("../data/texts/prefetch-index.txt"),
    ),
    ("ptr-hash.txt", include_str!("../data/texts/ptr-hash.txt")),
    (
        "rust-std-crates.txt",
        include_str!("../data/texts/rust-std-crates.txt"),
    ),
    ("rust-std.txt", include_str!("../data/texts/rust-std.txt")),
    ("ts-rs.txt", include_str!("../data/texts/ts-rs.txt")),
    ("vite.txt", include_str!("../data/texts/vite.txt")),
];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Exception {
    pub(crate) name: String,
    pub(crate) kind: Kind,
    pub(crate) version: Option<String>,
    licence: Option<String>,
    source: Option<String>,
    #[serde(default)]
    texts: Vec<String>,
    #[serde(default)]
    also: Vec<String>,
    #[serde(default)]
    leave_out: Vec<String>,
    #[serde(default)]
    not_shipped: bool,
    open: Option<String>,
    doubt: Option<String>,
    why: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Data {
    pub(crate) name: String,
    version: Option<String>,
    pub(crate) package: Option<String>,
    licence: String,
    source: String,
    #[serde(default)]
    files: Vec<String>,
    text: Option<String>,
    #[serde(default)]
    texts: Vec<String>,
    open: Option<String>,
    held: Option<String>,
    #[serde(default, rename = "why")]
    _why: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Built {
    pub file: String,
    /// What the same build made beside it, such as the script that loads it.
    #[serde(default)]
    pub also: Vec<String>,
    pub from: PathBuf,
    #[serde(default = "wasm")]
    pub target: String,
}

fn wasm() -> String {
    WASM.to_owned()
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct File {
    #[serde(default)]
    pub(crate) include: Vec<String>,
    #[serde(default)]
    pub(crate) package: Vec<Exception>,
    #[serde(default)]
    pub(crate) data: Vec<Data>,
    #[serde(default)]
    pub(crate) built: Vec<Built>,
}

pub(crate) struct Part {
    pub(crate) file: File,
    pub(crate) folder: Option<PathBuf>,
}

pub struct List {
    parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub name: String,
    pub what: String,
}

pub(crate) fn parse(text: &str, place: &str) -> Result<File> {
    let file: File = toml::from_str(text).map_err(|error| Problem(format!("{place}: {error}")))?;
    match file.package.iter().find(|one| one.why.trim().is_empty()) {
        Some(one) => Err(Problem(format!("{place}: {} does not say why", one.name))),
        None => Ok(file),
    }
}

fn text(folder: Option<&Path>, name: &str) -> Result<String> {
    if let Some(folder) = folder {
        return texts::read(&folder.join(name));
    }
    let (_, text) = TEXTS
        .iter()
        .find(|(known, _)| *known == name)
        .ok_or_else(|| Problem(format!("the shared list names the unknown text {name}")))?;
    Ok(text.trim_matches('\n').to_owned())
}

impl List {
    pub fn shared() -> Result<Self> {
        let file = parse(SHARED, "the shared list")?;
        Ok(Self {
            parts: vec![Part { file, folder: None }],
        })
    }

    pub fn with(mut self, path: &Path) -> Result<Self> {
        self.parts.splice(0..0, include::read(path)?);
        Ok(self)
    }

    pub fn built(&self) -> Vec<Built> {
        let parts = self.parts.iter();
        parts.flat_map(|part| part.file.built.clone()).collect()
    }

    pub fn declares(&self, file: &Path) -> bool {
        let Ok(wanted) = file.canonicalize() else {
            return false;
        };
        self.named()
            .flat_map(|(folder, name)| include::matching(folder, name))
            .any(|place| place.canonicalize().is_ok_and(|place| place == wanted))
    }

    /// The files the lists of the app name, without those inside a package.
    fn named(&self) -> impl Iterator<Item = (&Path, &str)> {
        let own = self
            .parts
            .iter()
            .filter_map(|part| Some((part.folder.as_deref()?, &part.file)));
        own.flat_map(|(folder, file)| {
            let built = file.built.iter();
            let built = built.flat_map(|one| std::iter::once(&one.file).chain(&one.also));
            let data = file.data.iter().filter(|data| data.package.is_none());
            let names = built.chain(data.flat_map(|data| &data.files));
            names.map(move |name| (folder, name.as_str()))
        })
    }

    /// The named files that are not there. A name with `*` is there when anything fits it.
    pub fn missing(&self) -> Vec<PathBuf> {
        self.named()
            .filter(|(folder, name)| include::matching(folder, name).is_empty())
            .map(|(folder, name)| include::plain(&folder.join(name)))
            .collect()
    }

    fn find(&self, kind: Kind, name: &str, version: &str) -> Option<(&Exception, Option<&Path>)> {
        self.parts.iter().find_map(|part| {
            let found = part.file.package.iter().find(|one| {
                one.kind == kind
                    && one.name == name
                    && one.version.as_ref().is_none_or(|known| known == version)
            })?;
            Some((found, part.folder.as_deref()))
        })
    }

    pub(crate) fn is_left_out(&self, kind: Kind, name: &str) -> bool {
        let mut all = self.parts.iter().flat_map(|part| &part.file.package);
        all.any(|one| one.kind == kind && one.not_shipped && one.name == name)
    }

    pub(crate) fn complete(&self, mut package: Package, folder: &Path) -> Result<Package> {
        let found = self.find(package.kind, &package.name, &package.version);
        let left_out = found.map_or(&[][..], |(one, _)| one.leave_out.as_slice());
        package.texts = texts::in_package(folder, left_out)?;
        package.texts.extend(self.data_texts(&package, folder)?);
        let Some((one, place)) = found else {
            return Ok(package);
        };
        if let Some(licence) = &one.licence {
            package.licence.clone_from(licence);
        }
        if let Some(source) = &one.source {
            package.source.clone_from(source);
        }
        for file in &one.also {
            package.texts.push(texts::read(&folder.join(file))?);
        }
        if package.texts.is_empty() {
            for name in &one.texts {
                package.texts.push(text(place, name)?);
            }
            package.open.clone_from(&one.open);
        }
        Ok(package)
    }

    fn data_texts(&self, package: &Package, folder: &Path) -> Result<Vec<String>> {
        let all = self.parts.iter().flat_map(|part| &part.file.data);
        all.filter(|data| data.package.as_deref() == Some(package.name.as_str()))
            .filter_map(|data| data.text.as_ref())
            .map(|name| texts::read(&folder.join(name)))
            .collect()
    }

    pub(crate) fn data(
        &self,
        wanted: &[&str],
        packages: &BTreeSet<Package>,
    ) -> Result<Vec<Package>> {
        let mut found = Vec::new();
        for part in &self.parts {
            let is_own = part.folder.is_some();
            for data in &part.file.data {
                let is_wanted = match &data.package {
                    Some(carrier) => comes_with(data, carrier, packages, is_own)?,
                    None => is_own || wanted.contains(&data.name.as_str()),
                };
                if is_wanted {
                    found.push(described(data, part.folder.as_deref())?);
                }
            }
        }
        if let Some(unknown) = wanted
            .iter()
            .find(|name| !found.iter().any(|part| part.name == **name))
        {
            return Err(Problem(format!("the list has no data {unknown}")));
        }
        Ok(found)
    }

    pub fn held(packages: &[Package]) -> Vec<Open> {
        let held = |package: &Package| {
            Some(Open {
                name: package.label(),
                what: package.held.clone()?,
            })
        };
        packages.iter().filter_map(held).collect()
    }

    pub fn doubts(&self, packages: &[Package]) -> Vec<Open> {
        let doubt = |package: &Package| {
            let (one, _) = self.find(package.kind, &package.name, &package.version)?;
            Some(Open {
                name: package.label(),
                what: one.doubt.clone()?,
            })
        };
        packages.iter().filter_map(doubt).collect()
    }

    pub fn open(packages: &[Package]) -> Vec<Open> {
        let open = |package: &Package| {
            Some(Open {
                name: package.label(),
                what: package.open.clone()?,
            })
        };
        packages.iter().filter_map(open).collect()
    }
}

fn comes_with(
    data: &Data,
    carrier: &str,
    packages: &BTreeSet<Package>,
    is_own: bool,
) -> Result<bool> {
    let (name, version) = carrier
        .split_once(' ')
        .map_or((carrier, None), |(name, version)| (name, Some(version)));
    let mut carriers = packages.iter().filter(|package| package.name == name);
    let Some(first) = carriers.next() else {
        return if is_own {
            Err(Problem(format!(
                "{} is listed for {carrier}, which is not shipped. Remove it from the list",
                data.name
            )))
        } else {
            Ok(false)
        };
    };
    let other = std::iter::once(first)
        .chain(carriers)
        .find(|package| version.is_some_and(|version| package.version != version));
    match other {
        Some(other) => Err(Problem(format!(
            "{} is listed for {carrier}, but {} is shipped. Look what it brings and correct the list",
            data.name,
            other.label()
        ))),
        None => Ok(true),
    }
}

fn described(data: &Data, folder: Option<&Path>) -> Result<Package> {
    if let (Some(folder), None) = (folder, &data.package) {
        for file in &data.files {
            if include::matching(folder, file).is_empty() {
                return Err(Problem(format!(
                    "{} names the file {file}, which does not exist",
                    data.name
                )));
            }
        }
    }
    let beside = data.text.iter().filter(|_| data.package.is_none());
    let held = data
        .texts
        .iter()
        .chain(beside)
        .map(|name| text(folder, name))
        .collect::<Result<Vec<_>>>()?;
    let is_in_package = data.package.is_some() && data.text.is_some();
    let is_covered = !held.is_empty() || is_in_package || data.licence == NEEDS_NO_TEXT;
    if !is_covered && data.open.is_none() {
        return Err(Problem(format!("{} has no licence text", data.name)));
    }
    Ok(Package {
        name: data.name.clone(),
        version: data.version.clone().unwrap_or_default(),
        kind: Kind::Data,
        licence: data.licence.clone(),
        source: data.source.clone(),
        texts: held,
        open: data.open.clone(),
        held: data.held.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_list_is_readable_and_names_only_known_texts() -> Result<()> {
        for part in &List::shared()?.parts {
            let packages = part.file.package.iter().flat_map(|one| &one.texts);
            for name in packages.chain(part.file.data.iter().flat_map(|one| &one.texts)) {
                text(None, name)?;
            }
        }
        Ok(())
    }
}
