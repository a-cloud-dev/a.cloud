mod home;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use minijinja::{Environment, UndefinedBehavior, Value, context, escape_formatter, path_loader};
use serde::Serialize;

use crate::apps::{self, App};
use crate::config::Config;
use crate::docs::{self, Page, Way};
use crate::error::{Error, Result, read, read_toml};
use crate::output::Output;
use crate::{built, check, live, markup, search, sources};

const FOLDER: &str = "target/site";

#[derive(Serialize)]
struct Group {
    title: String,
    is_folded: bool,
    pages: Vec<Way>,
}

#[derive(Serialize)]
struct Part {
    id: String,
    title: String,
    sign: String,
    summary: String,
    url: String,
    groups: Vec<Group>,
}

#[derive(Serialize)]
struct Category {
    id: String,
    name: String,
    url: String,
    sign: String,
    apps: Vec<String>,
}

struct Site<'a> {
    config: &'a Config,
    output: &'a Output,
    pages: &'a Environment<'a>,
}

pub fn build(root: &Path, instead: &BTreeMap<String, PathBuf>, is_offline: bool) -> Result<String> {
    let config = Config::read(root)?;
    let base = config.settings.base.trim_matches('/').to_owned();
    let output = Output::fresh(root.join(FOLDER).join(base), &config.settings.base)?;
    let sources = sources::open(root, instead)?;
    let (version, listed) = if is_offline {
        (version(root)?, BTreeSet::new())
    } else {
        let registry = config.settings.registry.as_deref();
        (
            live::version(&sources["core"].web)?,
            live::listed(registry)?,
        )
    };
    let built = built::read(root)?;
    let apps = apps::read(&sources["plugins"], &built, &config, &output, &listed)?;
    let reader = docs::Reader {
        config: &config,
        sources: &sources,
        output: &output,
    };
    let docs = reader.pages()?;
    let parts = parts(&config, &docs);
    let mut environment = environment(root, &config, &parts)?;
    environment.add_global("version", version);
    environment.add_global("is_store_open", apps.iter().any(|app| app.is_listed));
    let site = Site {
        config: &config,
        output: &output,
        pages: &environment,
    };
    output.copy_folder(&root.join("site/assets"), "assets")?;
    site.home(root, &apps)?;
    site.docs(&docs, &parts, &apps)?;
    site.store(&apps)?;
    site.write("404.html", "lost.html", Value::UNDEFINED)?;
    output.write("search.json", &search::index(&docs, &apps)?)?;
    let count = check::links(output.folder(), &config.settings.base)?;
    let handbook = serde_json::json!({
        "base": config.settings.base,
        "address": config.settings.address,
        "parts": parts,
        "pages": docs,
        "apps": apps,
    });
    std::fs::write(root.join("target/handbook.json"), handbook.to_string())
        .map_err(|cause| Error::about("handbook.json", cause))?;
    Ok(format!("{count} pages in {}", output.folder().display()))
}

fn environment<'a>(root: &Path, config: &Config, parts: &[Part]) -> Result<Environment<'a>> {
    let mut pages = Environment::new();
    pages.set_undefined_behavior(UndefinedBehavior::Strict);
    pages.set_debug(false);
    pages.set_formatter(|out, state, value| match value.as_str() {
        Some(text) if !value.is_safe() => Ok(out.write_str(&markup::escape(text))?),
        _ => escape_formatter(out, state, value),
    });
    pages.set_trim_blocks(true);
    pages.set_lstrip_blocks(true);
    pages.set_loader(path_loader(root.join("site/templates")));
    pages.add_global("base", config.settings.base.clone());
    pages.add_global("address", config.settings.address.clone());
    pages.add_global("language", config.settings.language.clone());
    pages.add_global("t", Value::from_serialize(&config.words));
    pages.add_global("parts", Value::from_serialize(parts));
    pages.add_global("signs", signs(root)?);
    Ok(pages)
}

fn signs(root: &Path) -> Result<Value> {
    let folder = root.join("site/signs");
    let listed =
        std::fs::read_dir(&folder).map_err(|cause| Error::about(folder.display(), cause))?;
    let mut found = BTreeMap::new();
    for entry in listed {
        let path = entry
            .map_err(|cause| Error::about(folder.display(), cause))?
            .path();
        if path.extension().is_some_and(|ending| ending == "svg") {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let drawn = read(&path)?.trim().to_owned();
            found.insert(name.into_owned(), Value::from_safe_string(drawn));
        }
    }
    Ok(Value::from_iter(found))
}

fn version(root: &Path) -> Result<String> {
    let manifest: toml::Table = read_toml(&root.join("Cargo.toml"))?;
    let found = manifest
        .get("workspace")
        .and_then(|table| table.get("package")?.get("version")?.as_str());
    found
        .map(str::to_owned)
        .ok_or_else(|| Error::new("Cargo.toml has no version"))
}

fn parts(config: &Config, docs: &[Page]) -> Vec<Part> {
    let mut pages = docs.iter().map(|page| Way {
        title: page.title.clone(),
        url: page.url.clone(),
    });
    let menu = config.menu.part.iter();
    menu.map(|part| {
        let groups: Vec<Group> = part
            .group
            .iter()
            .map(|group| Group {
                title: group.title.clone(),
                is_folded: group.is_folded,
                pages: pages.by_ref().take(group.page.len()).collect(),
            })
            .collect();
        let first = groups.first().and_then(|group| group.pages.first());
        Part {
            id: part.id.clone(),
            title: part.title.clone(),
            sign: part.sign.clone(),
            summary: part.summary.clone(),
            url: first.map_or_else(String::new, |way| way.url.clone()),
            groups,
        }
    })
    .collect()
}

impl Site<'_> {
    fn write(&self, path: &str, template: &str, value: Value) -> Result<()> {
        let folder = path.strip_suffix("index.html").unwrap_or(path);
        let page = self.pages.get_template(template);
        let html = page.and_then(|page| page.render(context! { page_path => folder, ..value }));
        let html = html.map_err(|cause| Error::about(template, cause))?;
        self.output.write(path, &html)
    }

    fn docs(&self, docs: &[Page], parts: &[Part], apps: &[App]) -> Result<()> {
        self.write("docs/index.html", "docs-home.html", Value::UNDEFINED)?;
        for part in parts {
            let own: Vec<&Page> = docs.iter().filter(|page| page.part == part.id).collect();
            for (at, page) in own.iter().enumerate() {
                let before = at.checked_sub(1).and_then(|at| own.get(at));
                let app = page.app.as_deref().map(|id| self.named(apps, id));
                let shown = context! {
                    app => app.transpose()?,
                    page => page,
                    part => part,
                    before => before.map(way),
                    after => own.get(at + 1).map(way),
                };
                self.write(&format!("{}index.html", page.path), "docs.html", shown)?;
            }
        }
        Ok(())
    }

    fn store(&self, apps: &[App]) -> Result<()> {
        let categories = self.categories(apps)?;
        let highlight = self.named(apps, &self.config.settings.highlight)?;
        let is_grouped = apps.len() >= self.config.settings.categories_from;
        let shown: &[Category] = if is_grouped { &categories } else { &[] };
        let shared = context! { apps => apps, categories => shown };
        let front = context! { highlight => highlight, category => (), ..shared.clone() };
        self.write("apps/index.html", "store.html", front)?;
        for category in shown {
            let path = format!("apps/category/{}/index.html", category.id);
            let shown = context! { highlight => (), category => category, ..shared.clone() };
            self.write(&path, "store.html", shown)?;
        }
        for app in apps {
            let category = categories.iter().find(|one| one.id == app.category);
            let shown = context! { app => app, category => category, ..shared.clone() };
            self.write(&format!("apps/{}/index.html", app.id), "app.html", shown)?;
        }
        Ok(())
    }

    fn named<'a>(&self, apps: &'a [App], id: &str) -> Result<&'a App> {
        apps.iter()
            .find(|app| app.id == id)
            .ok_or_else(|| Error::about("there is no app with the name", id))
    }

    fn categories(&self, apps: &[App]) -> Result<Vec<Category>> {
        let mut found: Vec<Category> = Vec::new();
        for app in apps {
            if let Some(known) = found.iter_mut().find(|one| one.id == app.category) {
                known.apps.push(app.id.clone());
                continue;
            }
            found.push(Category {
                name: self.config.word(&format!("category_{}", app.category))?,
                url: format!(
                    "{}apps/category/{}/",
                    self.config.settings.base, app.category
                ),
                sign: self.config.word(&format!("sign_{}", app.category))?,
                id: app.category.clone(),
                apps: vec![app.id.clone()],
            });
        }
        found.sort_by_key(|category| std::cmp::Reverse(category.apps.len()));
        Ok(found)
    }
}

fn way(page: &&Page) -> Way {
    Way {
        title: page.title.clone(),
        url: page.url.clone(),
    }
}

#[cfg(test)]
mod tests;
