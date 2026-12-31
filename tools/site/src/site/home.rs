use std::path::Path;

use minijinja::context;
use serde::Serialize;

use super::Site;
use crate::apps::App;
use crate::config::Step;
use crate::error::Result;
use crate::output::Picture;

const PICTURES: &str = "site/pictures/start";
const ICONS: &str = "site/icons";

#[derive(Serialize)]
struct Shown<'a> {
    id: &'a str,
    title: &'a str,
    says: &'a str,
    icon: Picture,
    wide: Picture,
    narrow: Picture,
    beside: Option<Picture>,
}

#[derive(Serialize)]
struct Coming<'a> {
    name: &'a str,
    says: &'a str,
    icon: Picture,
}

impl Site<'_> {
    pub(super) fn home(&self, root: &Path, apps: &[App]) -> Result<Vec<String>> {
        let settings = &self.config.settings;
        let day = self.steps(root, apps, &settings.day)?;
        let evening = self.steps(root, apps, &settings.evening)?;
        let coming = settings.coming.iter();
        let coming = coming
            .filter(|next| !apps.iter().any(|app| app.id == next.app && app.is_listed))
            .map(|next| {
                Ok(Coming {
                    name: &next.name,
                    says: &next.says,
                    icon: self.drawn(root, ICONS, &next.app, "svg", "")?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let shown = context! { first => day.first(), day => day.get(1..), evening, coming };
        self.write("index.html", "home.html", shown)?;
        let steps = settings.day.iter().chain(&settings.evening);
        Ok(steps.filter_map(|step| outdated(step, apps)).collect())
    }

    fn steps<'s>(&self, root: &Path, apps: &[App], steps: &'s [Step]) -> Result<Vec<Shown<'s>>> {
        steps
            .iter()
            .map(|step| self.step(root, apps, step))
            .collect()
    }

    fn step<'s>(&self, root: &Path, apps: &[App], step: &'s Step) -> Result<Shown<'s>> {
        let id = &step.id;
        let taken = |name: &str, alt: &str| self.drawn(root, PICTURES, name, "webp", alt);
        let beside = step.beside.as_ref();
        Ok(Shown {
            id,
            title: &step.title,
            says: &step.says,
            icon: match &step.app {
                Some(app) => self.named(apps, app)?.icon.clone(),
                None => self.drawn(root, ICONS, id, "svg", "")?,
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

fn outdated(step: &Step, apps: &[App]) -> Option<String> {
    let taken = &step.taken;
    let app = apps.iter().find(|app| app.id == taken.app)?;
    (app.version != taken.version).then(|| {
        format!(
            "the picture \"{}\" shows {} {}, the app is at {}",
            step.id, app.name, taken.version, app.version
        )
    })
}
