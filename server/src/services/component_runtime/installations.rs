use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use acloud_api::StoreOfferView;
use laravel::task;
use tokio::sync::watch;

const CAPACITY: usize = 64;

#[derive(Clone)]
pub(crate) enum Outcome {
    Installed,
    Confirm(Arc<StoreOfferView>),
}

pub(crate) type Verdict = Result<Outcome, laravel::Error>;

pub(crate) type Running = watch::Receiver<Option<Verdict>>;

#[derive(Clone)]
pub(crate) struct Asked {
    pub(crate) app: String,
    pub(crate) name: String,
    pub(crate) actor: i64,
    pub(crate) key: String,
}

pub(crate) struct Installation {
    pub(crate) app: String,
    pub(crate) name: String,
    pub(crate) verdict: Option<Verdict>,
}

struct Job {
    asked: Asked,
    running: Running,
}

impl Job {
    fn verdict(&self) -> Option<Verdict> {
        let verdict = self.running.borrow().clone();
        if verdict.is_some() || self.running.has_changed().is_ok() {
            return verdict;
        }
        Some(Err(laravel::Error::msg("the installation stopped early")))
    }
}

#[derive(Clone, Default)]
pub(crate) struct Installations {
    jobs: Arc<Mutex<HashMap<String, Job>>>,
    one_at_a_time: Arc<tokio::sync::Mutex<()>>,
}

impl Installations {
    fn jobs(&self) -> MutexGuard<'_, HashMap<String, Job>> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn join_or_start(
        &self,
        asked: Asked,
        work: impl Future<Output = Verdict> + Send + 'static,
    ) -> Result<Running, laravel::Error> {
        let mut jobs = self.jobs();
        if let Some(job) = jobs.get(&asked.app) {
            let is_same = job.asked.key == asked.key;
            match job.verdict() {
                None if is_same => return Ok(job.running.clone()),
                None => {
                    return Err(laravel::abort_with(
                        409,
                        "this app is already being prepared",
                    ));
                }
                Some(_) if is_same && job.asked.actor == asked.actor => {
                    return Ok(job.running.clone());
                }
                Some(_) => {}
            }
        } else {
            make_room(&mut jobs)?;
        }
        let (done, running) = watch::channel(None);
        let one_at_a_time = Arc::clone(&self.one_at_a_time);
        drop(task::spawn(async move {
            let _turn = one_at_a_time.lock().await;
            done.send_replace(Some(work.await));
        }));
        let kept = running.clone();
        jobs.insert(
            asked.app.clone(),
            Job {
                asked,
                running: kept,
            },
        );
        Ok(running)
    }

    pub(crate) fn delivered(&self, asked: &Asked) {
        let mut jobs = self.jobs();
        let is_answered = jobs
            .get(&asked.app)
            .is_some_and(|job| job.asked.key == asked.key && job.verdict().is_some());
        if is_answered {
            jobs.remove(&asked.app);
        }
    }

    pub(crate) fn show_to(&self, actor: i64) -> Vec<Installation> {
        let mut jobs = self.jobs();
        let mut shown = Vec::new();
        jobs.retain(|app, job| {
            let verdict = job.verdict();
            let is_theirs = job.asked.actor == actor;
            let is_over = verdict.is_some();
            if is_theirs || !is_over {
                shown.push(Installation {
                    app: app.clone(),
                    name: job.asked.name.clone(),
                    verdict,
                });
            }
            !(is_theirs && is_over)
        });
        shown.sort_by(|a, b| a.name.cmp(&b.name));
        shown
    }

    pub(crate) fn is_preparing(&self, app: &str) -> bool {
        self.jobs()
            .get(app)
            .is_some_and(|job| job.verdict().is_none())
    }
}

fn make_room(jobs: &mut HashMap<String, Job>) -> Result<(), laravel::Error> {
    if jobs.len() < CAPACITY {
        return Ok(());
    }
    let over = jobs
        .iter()
        .find(|(_, job)| job.verdict().is_some())
        .map(|(app, _)| app.clone());
    match over {
        Some(app) => {
            jobs.remove(&app);
            Ok(())
        }
        None => Err(laravel::abort_with(503, "too many apps are being prepared")),
    }
}

pub(crate) async fn within(mut running: Running, wait: Duration) -> Option<Verdict> {
    let ended = tokio::time::timeout(wait, running.wait_for(Option::is_some)).await;
    match ended {
        Err(_) => None,
        Ok(Ok(verdict)) => verdict.clone(),
        Ok(Err(_)) => Some(Err(laravel::Error::msg("the installation stopped early"))),
    }
}
