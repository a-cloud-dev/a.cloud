use std::path::Path;

use minijinja::context;
use serde::Serialize;

use super::Site;
use crate::apps::App;
use crate::config::{Own, Shown};
use crate::error::{Error, Result};
use crate::output::Picture;

#[derive(Serialize)]
struct Look {
    id: String,
    name: String,
    says: String,
    icon: String,
    url: Option<String>,
    picture: Picture,
}

impl Site<'_> {
    pub(super) fn home(&self, root: &Path, apps: &[App]) -> Result<()> {
        let settings = &self.config.settings;
        let looks = settings.strip.iter().map(|shown| match &shown.own {
            Some(own) => self.own(root, shown, own),
            None => self.of_app(shown, apps),
        });
        let looks = looks.collect::<Result<Vec<_>>>()?;
        let example = self.named(apps, &settings.allowed_example)?;
        let phone = example.pictures.iter().find(|one| one.height > one.width);
        let shown = context! { looks => looks, apps => apps, example => example, phone => phone };
        self.write("index.html", "home.html", shown)
    }

    fn own(&self, root: &Path, shown: &Shown, own: &Own) -> Result<Look> {
        let placed = |file: &str, alt: &str| {
            let name = file.rsplit('/').next().unwrap_or(file);
            self.output
                .picture(&root.join(file), &format!("pictures/{name}"), alt)
        };
        Ok(Look {
            id: shown.app.clone(),
            name: own.name.clone(),
            says: shown.says.clone(),
            icon: placed(&own.icon, "")?.src,
            url: None,
            picture: placed(&shown.picture, &shown.says)?,
        })
    }

    fn of_app(&self, shown: &Shown, apps: &[App]) -> Result<Look> {
        let app = self.named(apps, &shown.app)?;
        let ending = format!("/{}", shown.picture);
        let found = app.pictures.iter().find(|one| one.src.ends_with(&ending));
        let picture = found.ok_or_else(|| {
            Error::about("site/site.toml names an unknown picture", &shown.picture)
        })?;
        Ok(Look {
            id: app.id.clone(),
            name: app.name.clone(),
            says: shown.says.clone(),
            icon: app.icon.src.clone(),
            url: Some(app.url.clone()),
            picture: picture.clone(),
        })
    }
}
