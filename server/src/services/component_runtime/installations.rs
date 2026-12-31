use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use acloud_api::StoreOfferView;
use acloud_core::Cloud;
use acloud_core::installations::{Begun, State, Wanted};
use laravel::task;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::watch;

const LOOK: Duration = Duration::from_millis(250);
const TELL_AGAIN: Duration = Duration::from_secs(2);
const TOLD_WITHIN: Duration = Duration::from_secs(3600);
const INTERNAL: u16 = 500;

#[derive(Clone)]
pub(crate) enum Outcome {
    Installed,
    Confirm(Arc<StoreOfferView>),
}

pub(crate) type Verdict = Result<Outcome, laravel::Error>;

#[derive(Clone)]
pub(crate) struct Asked {
    pub(crate) app: String,
    pub(crate) name: String,
    pub(crate) actor: i64,
    pub(crate) key: String,
}

impl Asked {
    fn wanted(&self) -> Wanted<'_> {
        Wanted {
            app: &self.app,
            name: &self.name,
            actor: self.actor,
            request: &self.key,
        }
    }
}

pub(crate) struct Installation {
    pub(crate) app: String,
    pub(crate) name: String,
    pub(crate) verdict: Option<Verdict>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Told {
    Installed,
    Confirm(StoreOfferView),
    Refused { status: u16, reason: String },
}

impl Told {
    fn of(verdict: &Verdict) -> Self {
        match verdict {
            Ok(Outcome::Installed) => Self::Installed,
            Ok(Outcome::Confirm(offer)) => Self::Confirm((**offer).clone()),
            Err(error) => Self::Refused {
                status: error.status().as_u16(),
                reason: error.to_string(),
            },
        }
    }

    fn verdict(self) -> Verdict {
        match self {
            Self::Installed => Ok(Outcome::Installed),
            Self::Confirm(offer) => Ok(Outcome::Confirm(Arc::new(offer))),
            Self::Refused { status, reason } if status < INTERNAL => {
                Err(laravel::abort_with(status, reason))
            }
            Self::Refused { reason, .. } => Err(laravel::Error::msg(reason)),
        }
    }
}

fn stopped_early() -> laravel::Error {
    laravel::Error::msg("the installation stopped early")
}

fn verdict_of(state: State) -> Option<Verdict> {
    match state {
        State::Running => None,
        State::Stopped => Some(Err(stopped_early())),
        State::Over(outcome) => Some(match serde_json::from_value::<Told>(outcome) {
            Ok(told) => told.verdict(),
            Err(error) => Err(laravel::Error::msg(error.to_string())),
        }),
    }
}

pub(crate) type Here = watch::Receiver<Option<Verdict>>;

#[derive(Clone, Default)]
pub(crate) struct Installations {
    here: Arc<Mutex<HashMap<String, (String, Here)>>>,
    one_at_a_time: Arc<tokio::sync::Mutex<()>>,
}

impl Installations {
    fn here(&self) -> MutexGuard<'_, HashMap<String, (String, Here)>> {
        self.here.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn running_here(&self, asked: &Asked) -> Option<Here> {
        let here = self.here();
        let (key, running) = here.get(&asked.app)?;
        (*key == asked.key).then(|| running.clone())
    }

    pub(crate) async fn join_or_start(
        &self,
        cloud: &Cloud,
        asked: &Asked,
        work: impl Future<Output = Verdict> + Send + 'static,
    ) -> Result<Option<Here>, laravel::Error> {
        let server = cloud.servers.name();
        let begun = cloud.installations.begin(asked.wanted(), &server).await?;
        match begun {
            Begun::Here => Ok(Some(self.start(cloud, asked, server, work))),
            Begun::Before(_) => Ok(self.running_here(asked)),
            Begun::Another => Err(laravel::abort_with(
                409,
                "this app is already being prepared",
            )),
        }
    }

    fn start(
        &self,
        cloud: &Cloud,
        asked: &Asked,
        server: String,
        work: impl Future<Output = Verdict> + Send + 'static,
    ) -> Here {
        let (done, running) = watch::channel(None);
        let (cloud, asked) = (cloud.clone(), asked.clone());
        self.here()
            .insert(asked.app.clone(), (asked.key.clone(), running.clone()));
        let own = self.clone();
        let one_at_a_time = Arc::clone(&self.one_at_a_time);
        let working = task::spawn(async move {
            let _turn = one_at_a_time.lock().await;
            work.await
        });
        drop(task::spawn(async move {
            let verdict = working.await.unwrap_or_else(|_| Err(stopped_early()));
            if !is_told(&cloud, &asked, &server, &verdict).await {
                done.send_replace(Some(verdict.clone()));
                tell(&cloud, &asked, &server, &verdict).await;
            }
            own.here().remove(&asked.app);
            done.send_replace(Some(verdict));
        }));
        running
    }
}

pub(crate) async fn delivered(cloud: &Cloud, asked: &Asked) -> laravel::Result<()> {
    let told = cloud.installations.delivered(&asked.app, &asked.key).await;
    Ok(told?)
}

pub(crate) async fn within(
    cloud: &Cloud,
    app: &str,
    here: Option<Here>,
    wait: Duration,
) -> laravel::Result<Option<Verdict>> {
    let over = async {
        match here {
            Some(mut here) => match here.wait_for(Option::is_some).await {
                Ok(verdict) => Ok(verdict.clone()),
                Err(_) => Ok(Some(Err(stopped_early()))),
            },
            None => elsewhere(cloud, app).await,
        }
    };
    tokio::time::timeout(wait, over).await.unwrap_or(Ok(None))
}

async fn elsewhere(cloud: &Cloud, app: &str) -> laravel::Result<Option<Verdict>> {
    loop {
        let Some(state) = cloud.installations.state(app).await? else {
            return Ok(None);
        };
        if let Some(verdict) = verdict_of(state) {
            return Ok(Some(verdict));
        }
        tokio::time::sleep(LOOK).await;
    }
}

async fn is_told(cloud: &Cloud, asked: &Asked, server: &str, verdict: &Verdict) -> bool {
    let outcome = serde_json::to_value(Told::of(verdict)).unwrap_or(Value::Null);
    let told = cloud.installations.end(asked.wanted(), server, &outcome);
    told.await
        .inspect_err(|error| tracing::warn!(%error, app = asked.app, "cannot keep how it ended"))
        .is_ok()
}

async fn tell(cloud: &Cloud, asked: &Asked, server: &str, verdict: &Verdict) {
    let until = Instant::now() + TOLD_WITHIN;
    while Instant::now() < until {
        tokio::time::sleep(TELL_AGAIN).await;
        if is_told(cloud, asked, server, verdict).await {
            return;
        }
    }
}

pub(crate) async fn shown_to(cloud: &Cloud, actor: i64) -> laravel::Result<Vec<Installation>> {
    let found = cloud.installations.show_to(actor).await?;
    let shown = found.into_iter().map(|one| Installation {
        app: one.app,
        name: one.name,
        verdict: verdict_of(one.state),
    });
    Ok(shown.collect())
}

pub(crate) async fn is_preparing(cloud: &Cloud, app: &str) -> laravel::Result<bool> {
    Ok(cloud.installations.state(app).await? == Some(State::Running))
}
