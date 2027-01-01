use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Error, Result};
use crate::markup::escape;

const VECTOR: &str = "svg";
const VECTOR_SIZE: (usize, usize) = (96, 96);

#[derive(Clone, Serialize)]
pub struct Picture {
    pub src: String,
    pub width: usize,
    pub height: usize,
    pub alt: String,
    pub html: String,
}

impl Picture {
    pub fn blank() -> Self {
        Self {
            src: String::new(),
            width: 0,
            height: 0,
            alt: String::new(),
            html: "<img src=\"\" alt=\"\">".to_owned(),
        }
    }
}

pub struct Output {
    folder: PathBuf,
    base: String,
}

impl Output {
    pub fn fresh(folder: PathBuf, base: &str) -> Result<Self> {
        if folder.exists() {
            std::fs::remove_dir_all(&folder)
                .map_err(|cause| Error::about(folder.display(), cause))?;
        }
        Ok(Self {
            folder,
            base: base.to_owned(),
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn write(&self, path: &str, text: &str) -> Result<()> {
        let to = self.made(path)?;
        std::fs::write(&to, text).map_err(|cause| Error::about(to.display(), cause))
    }

    pub fn copy(&self, from: &Path, path: &str) -> Result<()> {
        let to = self.made(path)?;
        std::fs::copy(from, &to)
            .map(|_| ())
            .map_err(|cause| Error::about(from.display(), cause))
    }

    pub fn copy_folder(&self, from: &Path, path: &str) -> Result<()> {
        let listed =
            std::fs::read_dir(from).map_err(|cause| Error::about(from.display(), cause))?;
        for entry in listed {
            let entry = entry.map_err(|cause| Error::about(from.display(), cause))?;
            let below = format!("{path}/{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                self.copy_folder(&entry.path(), &below)?;
            } else {
                self.copy(&entry.path(), &below)?;
            }
        }
        Ok(())
    }

    pub fn picture(&self, from: &Path, path: &str, alt: &str) -> Result<Picture> {
        let light = self.placed(from, path)?;
        let stem = |file: &str| {
            file.rsplit_once('.')
                .map(|(name, ending)| format!("{name}-dark.{ending}"))
        };
        let dark = stem(&from.to_string_lossy())
            .map(PathBuf::from)
            .filter(|dark| dark.is_file())
            .zip(stem(path));
        let html = match dark {
            Some((dark, to)) => {
                let dark = self.placed(&dark, &to)?;
                light.tag(alt, " class=\"on-light\"") + &dark.tag(alt, " class=\"on-dark\"")
            }
            None => light.tag(alt, ""),
        };
        Ok(Picture {
            src: light.src,
            width: light.width,
            height: light.height,
            alt: alt.to_owned(),
            html,
        })
    }

    fn placed(&self, from: &Path, path: &str) -> Result<Placed> {
        let (width, height) = if from.extension().is_some_and(|ending| ending == VECTOR) {
            VECTOR_SIZE
        } else {
            let size =
                imagesize::size(from).map_err(|cause| Error::about(from.display(), cause))?;
            (size.width, size.height)
        };
        self.copy(from, path)?;
        Ok(Placed {
            src: format!("{}{path}", self.base),
            width,
            height,
        })
    }

    fn made(&self, path: &str) -> Result<PathBuf> {
        let to = self.folder.join(path);
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|cause| Error::about(folder.display(), cause))?;
        }
        Ok(to)
    }
}

struct Placed {
    src: String,
    width: usize,
    height: usize,
}

impl Placed {
    fn tag(&self, alt: &str, class: &str) -> String {
        format!(
            "<img{class} src=\"{}\" width=\"{}\" height=\"{}\" alt=\"{}\" loading=\"lazy\" decoding=\"async\">",
            escape(&self.src),
            self.width,
            self.height,
            escape(alt)
        )
    }
}
