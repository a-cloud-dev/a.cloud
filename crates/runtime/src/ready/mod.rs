use std::{
    collections::{HashMap, HashSet},
    fs::{DirBuilder, Permissions},
    hash::{Hash as _, Hasher},
    io,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use blake3::{Hash, OUT_LEN};
use bytes::Bytes;
use sha2::{Digest as _, Sha256};
use wash_runtime::cache::{Cache, CacheKey, CacheValue};
use wasmtime::{Engine, component::Component};

mod child;
#[cfg(target_os = "linux")]
mod map;
mod sealed;
mod tidy;

use child::NotCompiled;
pub use child::{compile_package, compiler_program};
use sealed::{Refusal, Subject};

const PURPOSE: &str = "a.cloud 2026-12-26 ready-made machine code of apps";
const ONLY_THE_SERVER: u32 = 0o700;

#[derive(Clone)]
pub struct ReadyApps {
    folder: PathBuf,
    key: [u8; OUT_LEN],
    compiler: PathBuf,
}

impl ReadyApps {
    pub fn new(folder: PathBuf, secret: &str, compiler: PathBuf) -> Self {
        Self {
            folder,
            key: blake3::derive_key(PURPOSE, secret.as_bytes()),
            compiler,
        }
    }

    fn prepare_folder(&self) -> io::Result<()> {
        DirBuilder::new()
            .recursive(true)
            .mode(ONLY_THE_SERVER)
            .create(&self.folder)?;
        if !self.folder.symlink_metadata()?.is_dir() {
            return Err(io::Error::other("the folder is a link"));
        }
        std::fs::set_permissions(&self.folder, Permissions::from_mode(ONLY_THE_SERVER))?;
        tempfile::tempfile_in(&self.folder).map(drop)
    }
}

struct Identity(blake3::Hasher);

impl Hasher for Identity {
    fn write(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    fn finish(&self) -> u64 {
        0
    }
}

fn identity(engine: &Engine) -> Hash {
    let mut identity = Identity(blake3::Hasher::new());
    engine.precompile_compatibility_hash().hash(&mut identity);
    identity.0.finalize()
}

#[derive(Default)]
pub(crate) struct Handed(Mutex<HashMap<String, Component>>);

impl Handed {
    fn components(&self) -> MutexGuard<'_, HashMap<String, Component>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait::async_trait]
impl Cache for Handed {
    async fn get_compiled(&self, key: &CacheKey) -> anyhow::Result<Option<CacheValue>> {
        Ok(self
            .components()
            .get(key.digest())
            .cloned()
            .map(CacheValue::new))
    }
}

pub(crate) struct Handover {
    handed: Arc<Handed>,
    digest: String,
}

impl Drop for Handover {
    fn drop(&mut self) {
        self.handed.components().remove(&self.digest);
    }
}

pub(crate) struct Shelf {
    apps: ReadyApps,
    engine: Engine,
    identity: Hash,
    handed: Arc<Handed>,
    in_use: Mutex<HashSet<String>>,
    problem: Mutex<Option<String>>,
    is_off: AtomicBool,
}

impl Shelf {
    pub(crate) fn open(apps: ReadyApps, engine: Engine, handed: Arc<Handed>) -> Arc<Self> {
        let problem = if cfg!(target_os = "linux") {
            apps.prepare_folder()
                .err()
                .map(|error| format!("{}: {error}", apps.folder.display()))
        } else {
            Some("ready-made code is used on Linux only".to_owned())
        };
        if let Some(problem) = &problem {
            tracing::warn!(%problem, "apps are compiled inside the server");
        }
        Arc::new(Self {
            identity: identity(&engine),
            apps,
            engine,
            handed,
            in_use: Mutex::default(),
            is_off: AtomicBool::new(problem.is_some()),
            problem: Mutex::new(problem),
        })
    }

    pub(crate) fn problem(&self) -> Option<String> {
        self.problem
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn switch_off(&self, problem: String) {
        self.is_off.store(true, Ordering::Relaxed);
        self.note(problem);
    }

    fn note(&self, problem: String) {
        let mut noted = self.problem.lock().unwrap_or_else(PoisonError::into_inner);
        if noted.is_none() {
            tracing::warn!(%problem, "apps are compiled inside the server");
            *noted = Some(problem);
        }
    }

    pub(crate) async fn hand_over(self: &Arc<Self>, package: &Bytes) -> Option<Handover> {
        if self.is_off.load(Ordering::Relaxed) {
            return None;
        }
        let subject = Subject {
            engine: self.identity,
            package: blake3::hash(package),
        };
        let component = match self.load(subject).await {
            Ok(component) => component,
            Err(refusal) => {
                self.throw_away(&subject, &refusal)?;
                self.make(subject, package).await?
            }
        };
        self.in_use
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(subject.file_name());
        let digest = format!("sha256:{:x}", Sha256::digest(package));
        self.handed.components().insert(digest.clone(), component);
        Some(Handover {
            handed: self.handed.clone(),
            digest,
        })
    }

    fn throw_away(&self, subject: &Subject, refusal: &Refusal) -> Option<()> {
        let name = subject.file_name();
        match refusal {
            Refusal::Missing => {
                tracing::info!(file = %name, "an app has no ready-made code yet, it is compiled");
                Some(())
            }
            Refusal::Damaged => {
                tracing::warn!(file = %name, reason = %refusal, "ready-made code of an app is thrown away and compiled anew");
                tidy::remove(&self.apps.folder.join(name))
                    .map_err(|error| self.switch_off(error.to_string()))
                    .ok()
            }
            Refusal::Io(error) => {
                self.switch_off(error.to_string());
                None
            }
        }
    }

    async fn compiled(&self, subject: &Subject, package: &Bytes) -> Option<Vec<u8>> {
        match child::compile(&self.apps.compiler, package, self.identity).await {
            Ok(code) => Some(code),
            Err(NotCompiled::Refused(reason)) => {
                tracing::warn!(file = %subject.file_name(), %reason, "the compiler refuses an app");
                None
            }
            Err(error) => {
                self.note(error.to_string());
                None
            }
        }
    }

    async fn make(self: &Arc<Self>, subject: Subject, package: &Bytes) -> Option<Component> {
        let code = self.compiled(&subject, package).await?;
        let shelf = self.clone();
        let saved = tokio::task::spawn_blocking(move || shelf.save_now(&subject, code));
        let saved = saved
            .await
            .unwrap_or_else(|error| Err(io::Error::other(error)));
        if let Err(error) = saved {
            self.switch_off(error.to_string());
            return None;
        }
        match self.load(subject).await {
            Ok(component) => Some(component),
            Err(Refusal::Io(error)) => {
                self.switch_off(error.to_string());
                None
            }
            Err(refusal) => {
                tracing::warn!(%refusal, "new ready-made code of an app is not usable");
                None
            }
        }
    }

    fn save_now(&self, subject: &Subject, code: Vec<u8>) -> io::Result<()> {
        let folder: &Path = &self.apps.folder;
        sealed::save(folder, &self.apps.key, subject, &code)?;
        drop(code);
        let in_use = self.in_use.lock().unwrap_or_else(PoisonError::into_inner);
        let keep = in_use
            .iter()
            .cloned()
            .chain([subject.file_name()])
            .collect();
        if let Err(error) = tidy::tidy(folder, &keep) {
            tracing::warn!(%error, "unused ready-made code of apps could not be removed");
        }
        Ok(())
    }

    async fn load(self: &Arc<Self>, subject: Subject) -> Result<Component, Refusal> {
        let shelf = self.clone();
        tokio::task::spawn_blocking(move || shelf.load_now(&subject))
            .await
            .unwrap_or_else(|error| Err(io::Error::other(error).into()))
    }

    fn load_now(&self, subject: &Subject) -> Result<Component, Refusal> {
        let folder: &Path = &self.apps.folder;
        let code = sealed::open(folder, &self.apps.key, subject)?;
        let component = mapped(&self.engine, &code)?;
        let _ = tidy::touch(&folder.join(subject.file_name()));
        Ok(component)
    }
}

#[cfg(target_os = "linux")]
fn mapped(engine: &Engine, code: &sealed::Checked) -> io::Result<Component> {
    map::map(engine, code).map_err(|error| io::Error::other(format!("{error:#}")))
}

#[cfg(not(target_os = "linux"))]
fn mapped(_: &Engine, code: &sealed::Checked) -> io::Result<Component> {
    let _ = code.file();
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(test)]
mod tests;
