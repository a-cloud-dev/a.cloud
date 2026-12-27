use std::{
    collections::{HashMap, HashSet},
    fs::{DirBuilder, Permissions},
    hash::{Hash as _, Hasher},
    io,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use blake3::{Hash, OUT_LEN};
use bytes::Bytes;
use sha2::{Digest as _, Sha256};
use tokio::{sync::Semaphore, time::Instant};
use wash_runtime::cache::{Cache, CacheKey, CacheValue};
use wasmtime::{Engine, component::Component};

mod child;
#[cfg(target_os = "linux")]
mod map;
mod preparing;
mod refused;
mod sealed;
mod tidy;

pub use child::{compile_package, compiler_program};
use preparing::{Found, Preparations, Work};
pub use preparing::{Waits, Wanted};
use refused::Refused;
use sealed::{Refusal, Subject};
use tidy::InUse;

use crate::error::Error;

const PURPOSE: &str = "a.cloud 2026-12-26 ready-made machine code of apps";
const ONLY_THE_SERVER: u32 = 0o700;

#[derive(Clone)]
pub struct ReadyApps {
    folder: PathBuf,
    key: [u8; OUT_LEN],
    compiler: PathBuf,
    waits: Waits,
}

impl ReadyApps {
    pub fn new(folder: PathBuf, secret: &str, compiler: PathBuf) -> Self {
        Self {
            folder,
            key: blake3::derive_key(PURPOSE, secret.as_bytes()),
            compiler,
            waits: Waits::default(),
        }
    }

    pub fn with_waits(self, waits: Waits) -> Self {
        Self { waits, ..self }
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
        if tidy::forbids_code(&self.folder)? {
            return Err(io::Error::other("the file system is mounted with noexec"));
        }
        sealed::nameless_file(&self.folder).map(drop)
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
pub(crate) struct Handed {
    components: Mutex<HashMap<String, Component>>,
    compiled_in_server: AtomicU64,
}

impl Handed {
    pub(crate) fn compiled_in_server(&self) -> u64 {
        self.compiled_in_server.load(Ordering::Relaxed)
    }

    fn components(&self) -> MutexGuard<'_, HashMap<String, Component>> {
        locked(&self.components)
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

    async fn put_compiled(&self, _: &CacheKey, _: CacheValue) -> anyhow::Result<()> {
        self.compiled_in_server.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) struct HandedOver {
    _offer: Offer,
    pub(crate) held: Held,
}

struct Offer {
    handed: Arc<Handed>,
    digest: String,
}

impl Drop for Offer {
    fn drop(&mut self) {
        self.handed.components().remove(&self.digest);
    }
}

pub(crate) struct Held {
    shelf: Arc<Shelf>,
    name: String,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.shelf.release(&self.name);
    }
}

struct Mapped {
    component: Component,
    bytes: u64,
}

pub(crate) struct Shelf {
    apps: ReadyApps,
    engine: Engine,
    identity: Hash,
    handed: Arc<Handed>,
    in_use: Mutex<InUse>,
    refused: Refused,
    harmless: Mutex<HashSet<Hash>>,
    preparations: Preparations,
    turns: Semaphore,
    ended: AtomicU64,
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
            refused: Refused::default(),
            harmless: Mutex::default(),
            preparations: Preparations::default(),
            turns: preparing::turns(),
            ended: AtomicU64::default(),
            is_off: AtomicBool::new(problem.is_some()),
            problem: Mutex::new(problem),
        })
    }

    pub(crate) fn problem(&self) -> Option<String> {
        locked(&self.problem).clone()
    }

    fn switch_off(&self, problem: String) {
        self.is_off.store(true, Ordering::Relaxed);
        self.note(problem);
    }

    fn note(&self, problem: String) {
        let mut noted = locked(&self.problem);
        if noted.is_none() {
            tracing::warn!(%problem, "apps are compiled inside the server");
            *noted = Some(problem);
        }
    }

    pub(crate) async fn hand_over(
        self: &Arc<Self>,
        package: &Bytes,
        until: Option<Instant>,
    ) -> Result<Option<HandedOver>, Error> {
        let subject = Subject {
            engine: self.identity,
            package: blake3::hash(package),
        };
        if until.is_none() {
            self.refused.forget(&subject.package);
        }
        let mut found = self.find(subject).await;
        if !matches!(found, Found::Ready(_)) && !self.is_harmless(&subject.package) {
            self.refused.require_absent(&subject.package)?;
            let work = Work {
                subject,
                package: package.clone(),
                has_place: matches!(found, Found::Absent),
            };
            let is_stored = work.has_place;
            self.prepared(work, until).await?;
            if is_stored {
                found = self.find(subject).await;
            }
            if matches!(found, Found::Absent) && !self.is_harmless(&subject.package) {
                return Err(preparing::not_now());
            }
        }
        let Found::Ready(mapped) = found else {
            return Ok(None);
        };
        let held = self.hold(self.name(&subject), mapped.bytes);
        let digest = format!("sha256:{:x}", Sha256::digest(package));
        self.handed
            .components()
            .insert(digest.clone(), mapped.component);
        let offer = Offer {
            handed: self.handed.clone(),
            digest,
        };
        Ok(Some(HandedOver {
            _offer: offer,
            held,
        }))
    }

    async fn find(self: &Arc<Self>, subject: Subject) -> Found {
        if self.is_off.load(Ordering::Relaxed) {
            return Found::NoPlace;
        }
        match self.load(subject).await {
            Ok(mapped) => Found::Ready(mapped),
            Err(refusal) => self.throw_away(&subject, &refusal),
        }
    }

    fn name(&self, subject: &Subject) -> String {
        subject.file_name(&self.apps.key)
    }

    fn hold(self: &Arc<Self>, name: String, bytes: u64) -> Held {
        let mut in_use = locked(&self.in_use);
        let copies = in_use.entry(name.clone()).or_default();
        copies.count += 1;
        copies.bytes = bytes;
        Held {
            shelf: self.clone(),
            name,
        }
    }

    fn release(&self, name: &str) {
        let folder: &Path = &self.apps.folder;
        let _ = tidy::touch(&folder.join(name));
        let mut in_use = locked(&self.in_use);
        if let Some(copies) = in_use.get_mut(name) {
            copies.count -= 1;
            if copies.count == 0 {
                in_use.remove(name);
            }
        }
        if let Err(error) = tidy::remove_long_unused(folder, &in_use) {
            tracing::warn!(%error, "unused ready-made code of apps could not be removed");
        }
    }

    fn throw_away(&self, subject: &Subject, refusal: &Refusal) -> Found {
        let name = self.name(subject);
        match refusal {
            Refusal::Missing => {
                tracing::info!(file = %name, "an app has no ready-made code yet, it is compiled");
                return Found::Absent;
            }
            Refusal::Io(error) => {
                self.switch_off(error.to_string());
                return Found::NoPlace;
            }
            Refusal::Damaged => {}
            Refusal::Unusable(_) => {
                self.harmless(subject.package);
                self.note(refusal.to_string());
            }
        }
        tracing::warn!(file = %name, reason = %refusal, "ready-made code of an app is thrown away");
        match tidy::remove(&self.apps.folder.join(name)) {
            Ok(()) => Found::Absent,
            Err(error) => {
                self.note(error.to_string());
                Found::NoPlace
            }
        }
    }

    async fn save(self: &Arc<Self>, subject: Subject, code: Vec<u8>) -> bool {
        let shelf = self.clone();
        let saved = tokio::task::spawn_blocking(move || shelf.save_now(&subject, code));
        let saved = saved
            .await
            .unwrap_or_else(|error| Err(io::Error::other(error)));
        match saved {
            Ok(true) => return true,
            Ok(false) => {
                self.note(
                    "there is not enough room for the ready-made code of all apps".to_owned(),
                );
            }
            Err(error) => self.switch_off(error.to_string()),
        }
        false
    }

    fn save_now(&self, subject: &Subject, code: Vec<u8>) -> io::Result<bool> {
        let folder: &Path = &self.apps.folder;
        let budget = tidy::budget(folder)?;
        if !tidy::make_room(folder, &locked(&self.in_use), code.len() as u64, budget)? {
            return Ok(false);
        }
        sealed::save(folder, &self.apps.key, subject, &code)?;
        Ok(true)
    }

    async fn load(self: &Arc<Self>, subject: Subject) -> Result<Mapped, Refusal> {
        let shelf = self.clone();
        tokio::task::spawn_blocking(move || shelf.load_now(&subject))
            .await
            .unwrap_or_else(|error| Err(io::Error::other(error).into()))
    }

    fn load_now(&self, subject: &Subject) -> Result<Mapped, Refusal> {
        let folder: &Path = &self.apps.folder;
        let code = sealed::open(folder, &self.apps.key, subject)?;
        let bytes = code.file().metadata()?.len();
        let component = mapped(&self.engine, &code)?;
        let _ = tidy::touch(&folder.join(self.name(subject)));
        Ok(Mapped { component, bytes })
    }
}

#[cfg(target_os = "linux")]
fn mapped(engine: &Engine, code: &sealed::Checked) -> Result<Component, Refusal> {
    map::map(engine, code).map_err(|error| Refusal::Unusable(format!("{error:#}")))
}

#[cfg(not(target_os = "linux"))]
fn mapped(_: &Engine, _: &sealed::Checked) -> Result<Component, Refusal> {
    Err(Refusal::Unusable("Linux only".to_owned()))
}

#[cfg(test)]
mod tests;
