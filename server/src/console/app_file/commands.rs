use std::path::{Path, PathBuf};

use acloud_api::{
    ManageAdoptRequest, ManageApplyRequest, ManagePlanRequest, ManagePlanView, OfferedSettings,
    WantedState,
};
use laravel::console::{Console, clap, command};

use super::door::{Door, No, Told, something_else, told};
use super::file::{self, Variables, Written};
use super::shown;

const FILE: &str = "acloud.toml";
const REFUSED: u8 = 1;
const CHANGES: u8 = 3;
const TRY_AGAIN: u8 = 4;

fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn finished(outcome: Told<()>, console: &mut Console) -> laravel::Result<u8> {
    ended(outcome.map(|()| 0), console)
}

fn ended(outcome: Told<u8>, console: &mut Console) -> laravel::Result<u8> {
    let no = match outcome {
        Ok(code) => return Ok(code),
        Err(no) => no,
    };
    for line in shown::refusal(&no) {
        console.error(line);
    }
    Ok(if no.is_passing { TRY_AGAIN } else { REFUSED })
}

struct Asked {
    door: Door,
    wanted: WantedState,
    variables: Variables,
}

async fn written(path: &Path, removes: bool) -> Told<Asked> {
    let text = tokio::fs::read_to_string(path).await;
    let text = text.map_err(|error| told(format!("{}: {error}", path.display())))?;
    let Written {
        manager,
        variables,
        mut wanted,
    } = file::read(&text, variable)?;
    wanted.remove |= removes;
    let door = Door::from_environment(variable)?;
    door.require_manager(manager.as_deref()).await?;
    Ok(Asked {
        door,
        wanted,
        variables,
    })
}

async fn planned(asked: &Asked) -> Told<ManagePlanView> {
    let body = ManagePlanRequest {
        wanted: asked.wanted.clone(),
    };
    let view: ManagePlanView = asked.door.post("/manage/v1/plan", &body).await?;
    if !shown::is_mark(&view.seen) {
        return Err(something_else());
    }
    Ok(shown::with_variables(view, &asked.variables))
}

fn mark(text: &str) -> Result<String, &'static str> {
    let is_mark = shown::is_mark(text);
    is_mark
        .then(|| text.to_owned())
        .ok_or("a mark is the 64 characters that plan shows")
}

fn show(view: &ManagePlanView, console: &mut Console) {
    for line in shown::plan(view) {
        console.line(line);
    }
    if !view.is_changing {
        console.success("Nothing to change.");
    }
    console.info(format!("Mark of this plan, for --seen: {}", view.seen));
}

#[derive(clap::Parser)]
#[command(
    name = "plan",
    about = "Show what a file with apps would change, and change nothing"
)]
pub(super) struct Plan {
    #[arg(default_value = FILE, help = "The file with the apps")]
    file: PathBuf,
    #[arg(
        long,
        help = "Also remove apps of the set that are missing in the file"
    )]
    remove: bool,
    #[arg(long, help = "Write the plan as JSON, for programs")]
    json: bool,
    #[arg(long, help = "End with the code 3 if something would change")]
    check: bool,
}

#[command]
impl Plan {
    async fn handle(self, console: &mut Console) -> laravel::Result<u8> {
        let outcome = self.show(console).await;
        ended(outcome, console)
    }
}

impl Plan {
    async fn show(&self, console: &mut Console) -> Told<u8> {
        let view = planned(&written(&self.file, self.remove).await?).await?;
        if self.json {
            let text = serde_json::to_string_pretty(&view);
            console.line(text.map_err(|error| told(error.to_string()))?);
        } else {
            show(&view, console);
        }
        let is_told = self.check && view.is_changing;
        Ok(if is_told { CHANGES } else { 0 })
    }
}

#[derive(clap::Parser)]
#[command(
    name = "apply",
    about = "Install, change and configure apps as a file says"
)]
pub(super) struct Apply {
    #[arg(default_value = FILE, help = "The file with the apps")]
    file: PathBuf,
    #[arg(
        long,
        help = "Also remove apps of the set that are missing in the file"
    )]
    remove: bool,
    #[arg(long, help = "Do not ask, apply the plan that is shown")]
    yes: bool,
    #[arg(
        long,
        value_parser = mark,
        help = "Apply only if the plan is still the one with this mark"
    )]
    seen: Option<String>,
}

fn nobody_to_ask() -> No {
    told(
        "Nothing was changed: there is no terminal to ask on. Apply this plan with --yes, or only \
         exactly this one with --seen and its mark.",
    )
}

fn outdated() -> No {
    No {
        is_passing: true,
        ..told("Refused: Something changed since the plan. Nothing was done.")
    }
}

#[command]
impl Apply {
    async fn handle(self, console: &mut Console) -> laravel::Result<u8> {
        let asked = match written(&self.file, self.remove).await {
            Ok(found) => found,
            Err(no) => return finished(Err(no), console),
        };
        let view = match planned(&asked).await {
            Ok(view) => view,
            Err(no) => return finished(Err(no), console),
        };
        let is_outdated = self.seen.as_ref().is_some_and(|seen| *seen != view.seen);
        if is_outdated {
            console.error("Something changed since the plan. This is the plan now:");
        }
        show(&view, console);
        if is_outdated {
            return finished(Err(outdated()), console);
        }
        let is_agreed = self.yes || self.seen.is_some();
        if view.is_changing && !is_agreed && !console.is_interactive() {
            return finished(Err(nobody_to_ask()), console);
        }
        if view.is_changing
            && !is_agreed
            && !console.confirm("Change this now?").default(false).await?
        {
            console.info("Nothing was changed.");
            return Ok(REFUSED);
        }
        let Asked { door, wanted, .. } = asked;
        let body = ManageApplyRequest {
            seen: self.seen.unwrap_or(view.seen),
            wanted,
        };
        let done = door.post::<ManagePlanView>("/manage/v1/apply", &body).await;
        if let Ok(view) = &done {
            console.success("Everything is as the file says.");
            for line in shown::to_start(view) {
                console.line(line);
            }
        }
        finished(done.map(drop), console)
    }
}

#[derive(clap::Parser)]
#[command(
    name = "export",
    about = "Write the present apps and their settings as a file"
)]
pub(super) struct Export {
    #[arg(long, default_value = "main", help = "The name of the set in the file")]
    set: String,
}

#[command]
impl Export {
    async fn handle(self, console: &mut Console) -> laravel::Result<u8> {
        let outcome = self.text().await;
        finished(outcome.map(|text| console.line(text)), console)
    }
}

impl Export {
    async fn text(&self) -> Told<String> {
        let door = Door::from_environment(variable)?;
        let query = [("set", self.set.as_str())];
        let state: WantedState = door.get("/manage/v1/state", &query).await?;
        Ok(file::write(&state)?)
    }
}

#[derive(clap::Parser)]
#[command(
    name = "adopt",
    about = "Take apps that were set up by hand into a set, without changing them"
)]
pub(super) struct Adopt {
    #[arg(help = "The apps")]
    apps: Vec<String>,
    #[arg(long = "source", help = "A source of apps to take in too")]
    sources: Vec<String>,
    #[arg(long = "pool", help = "A pool of servers to take in too (a trial)")]
    pools: Vec<String>,
    #[arg(
        long,
        default_value = "main",
        help = "The set they belong to from now on"
    )]
    set: String,
}

#[command]
impl Adopt {
    async fn handle(self, console: &mut Console) -> laravel::Result<u8> {
        let outcome = self.take().await;
        if outcome.is_ok() {
            console.success("Taken in. From now on they change only by the file.");
        }
        finished(outcome, console)
    }
}

impl Adopt {
    async fn take(self) -> Told<()> {
        if self.apps.is_empty() && self.sources.is_empty() && self.pools.is_empty() {
            return Err(told("Name an app, a source or a pool."));
        }
        let door = Door::from_environment(variable)?;
        let body = ManageAdoptRequest {
            set: self.set,
            sources: self.sources,
            pools: self.pools,
            apps: self.apps,
        };
        door.send("/manage/v1/adopt", &body).await.map(drop)
    }
}

#[derive(clap::Parser)]
#[command(
    name = "settings",
    about = "List the settings an app offers, as in chat or chat@0.4.0"
)]
pub(super) struct Settings {
    #[arg(help = "The app, with @ and a version for exactly this one")]
    app: String,
}

#[command]
impl Settings {
    async fn handle(self, console: &mut Console) -> laravel::Result<u8> {
        let outcome = self.offered().await.map(|offered| {
            console.line(shown::plain(&format!(
                "{} {}",
                offered.app, offered.version
            )));
            let rows = shown::settings(&offered);
            if rows.is_empty() {
                console.line("It has no settings.");
            } else {
                let headers = ["Name", "Kind", "Default", "Required", "Meaning"];
                console.table(headers, rows);
            }
        });
        finished(outcome, console)
    }
}

impl Settings {
    async fn offered(&self) -> Told<OfferedSettings> {
        let (app, version) = match self.app.split_once('@') {
            Some((app, version)) => (app, Some(version)),
            None => (self.app.as_str(), None),
        };
        let is_name = |one: char| one.is_ascii_alphanumeric() || one == '-' || one == '_';
        if app.is_empty() || !app.chars().all(is_name) {
            return Err(told("Write the app as in chat or chat@0.4.0."));
        }
        let door = Door::from_environment(variable)?;
        let query: Vec<_> = version
            .map(|version| ("version", version))
            .into_iter()
            .collect();
        let path = format!("/manage/v1/apps/{app}/settings");
        door.get(&path, &query).await
    }
}
