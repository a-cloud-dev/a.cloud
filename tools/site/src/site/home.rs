use std::path::Path;

use minijinja::context;
use serde::Serialize;

use super::Site;
use crate::apps::App;
use crate::config::Step;
use crate::error::Result;
use crate::output::Picture;
use crate::registry::number;

const PICTURES: &str = "site/pictures/start";
const ICONS: &str = "site/icons";

#[derive(Serialize)]
struct Shown<'a> {
    id: &'a str,
    app: &'a str,
    title: &'a str,
    says: &'a str,
    icon: Picture,
    wide: Picture,
    narrow: Picture,
    beside: Option<Picture>,
}

impl Site<'_> {
    pub(super) fn home(&self, root: &Path, apps: &[App]) -> Result<Vec<String>> {
        let settings = &self.config.settings;
        let day = self.steps(root, apps, &settings.day)?;
        let evening = self.steps(root, apps, &settings.evening)?;
        let blank = App::blank(self.config)?;
        let shown = context! { first => day.first(), day => day.get(1..), evening, apps, blank };
        self.write("index.html", "home.html", shown)?;
        let steps = settings.day.iter().chain(&settings.evening);
        Ok(steps.filter_map(|step| noted(step, apps)).collect())
    }

    fn steps<'s>(&self, root: &Path, apps: &[App], steps: &'s [Step]) -> Result<Vec<Shown<'s>>> {
        let shown = steps.iter().filter_map(|step| {
            let app = shown_by(step, apps)?;
            Some(self.step(root, app, step))
        });
        shown.collect()
    }

    fn step<'s>(&self, root: &Path, app: &App, step: &'s Step) -> Result<Shown<'s>> {
        let id = &step.id;
        let taken = |name: &str, alt: &str| self.drawn(root, PICTURES, name, "webp", alt);
        let beside = step.beside.as_ref();
        Ok(Shown {
            id,
            app: &step.taken.app,
            title: &step.title,
            says: &step.says,
            icon: match &step.icon {
                Some(icon) => self.drawn(root, ICONS, icon, "svg", "")?,
                None => app.icon.clone(),
            },
            wide: taken(id, &step.alt)?,
            narrow: taken(&format!("{id}-phone"), &step.alt)?,
            beside: beside
                .map(|alt| taken(&format!("{id}-beside"), alt))
                .transpose()?,
        })
    }

    fn drawn(&self, root: &Path, from: &str, name: &str, kind: &str, alt: &str) -> Result<Picture> {
        let file = format!("{name}.{kind}");
        let to = format!("pictures/start/{file}");
        self.output.picture(&root.join(from).join(file), &to, alt)
    }
}

fn shown_by<'a>(step: &Step, apps: &'a [App]) -> Option<&'a App> {
    let app = apps.iter().find(|app| app.id == step.taken.app)?;
    (number(&app.version) >= number(&step.taken.version)).then_some(app)
}

fn noted(step: &Step, apps: &[App]) -> Option<String> {
    let taken = &step.taken;
    let Some(app) = shown_by(step, apps) else {
        return Some(format!(
            "the step \"{}\" is left out until the store has {} {}",
            step.id, taken.app, taken.version
        ));
    };
    (app.version != taken.version).then(|| {
        format!(
            "the picture \"{}\" shows {} {}, the store has {}",
            step.id, app.name, taken.version, app.version
        )
    })
}
