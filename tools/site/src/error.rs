use std::fmt::{self, Display};
use std::path::Path;

#[derive(Debug)]
pub struct Error(String);

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    pub fn about(what: impl Display, cause: impl Display) -> Self {
        Self(format!("{what}: {cause}"))
    }

    pub fn all(problems: &[String]) -> Result<()> {
        if problems.is_empty() {
            return Ok(());
        }
        Err(Self(problems.join("\n")))
    }
}

impl Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

pub fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|cause| Error::about(path.display(), cause))
}

pub fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    toml::from_str(&read(path)?).map_err(|cause| Error::about(path.display(), cause))
}
