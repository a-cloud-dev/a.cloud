mod home;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use minijinja::{Environment, UndefinedBehavior, Value, context, escape_formatter, path_loader};
use serde::Serialize;

use crate::apps::{self, App};
use crate::config::Config;
use crate::docs::{self, Page, Way};
use crate::error::{Error, Result, read, read_toml};
use crate::output::Output;
use crate::registry::Registry;
use crate::store::{self, Category};
use crate::{check, live, markup, mentioned, search, sources};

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
    summary: String,
    url: String,
    groups: Vec<Group>,
}

struct Site<'a> {
    config: &'a Config,
    output: &'a Output,
    pages: &'a Environment<'a>,
}

const REGISTRY: &str = "registry";
const SDK: &str = "sdk";

pub fn build(root: &Path, given: &BTreeMap<String, PathBuf>, is_offline: bool) -> Result<String> {
    let elsewhere = mentioned::ELSEWHERE.map(|(name, _)| name);
    let is_known = |name: &str| [REGISTRY, SDK].contains(&name) || elsewhere.contains(&name);
    if let Some(unknown) = given.keys().find(|name| !is_known(name)) {
        return Err(Error::new(format!("no folder is called {unknown}")));
    }
    let config = Config::read(root)?;
    let base = config.settings.base.trim_matches('/').to_owned();
    let output = Output::fresh(root.join(FOLDER).join(base), &config.settings.base)?;
    let sources = sources::open(root, given)?;
    let version = if is_offline {
        version(root)?
    } else {
        live::version(&sources["core"].web)?
    };
    let registry = Registry::open(root, &config.settings, given.get(REGISTRY), is_offline)?;
    let apps = apps::read(&registry, &config, &output)?;
    let reader = docs::Reader {
        config: &config,
        sources: &sources,
        output: &output,
    };
    let docs = reader.pages()?;
    let parts = parts(&config, &docs);
    let mut environment = environment(root, &config, &parts)?;
    environment.add_global("version", version);
    let site = Site {
        config: &config,
        output: &output,
        pages: &environment,
    };
    output.copy_folder(&root.join("site/assets"), "assets")?;
    let mut notes = mentioned::missing(root, given, &apps)?;
    notes.extend(site.home(root, &apps)?);
    notes.extend(site.docs(&docs, &apps)?);
    site.store(&apps, &registry)?;
    site.write("404.html", "lost.html", Value::UNDEFINED)?;
    output.write("search.json", &search::index(&docs, &apps)?)?;
    output.write("sitemap.xml", &site.map(&apps))?;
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
    let pages = format!("{count} pages in {}", output.folder().display());
    notes.push(pages);
    Ok(notes.join("\n"))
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
    pages.add_global("registry", config.settings.registry.clone());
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

    fn docs(&self, docs: &[Page], apps: &[App]) -> Result<Vec<String>> {
        self.output.write("docs/index.html", "")?;
        let mut notes = Vec::new();
        for page in docs {
            let named = page.app.as_deref();
            let app = named.and_then(|id| apps.iter().find(|app| app.id == id));
            if let (Some(id), None) = (named, app) {
                notes.push(format!(
                    "{} is about {id}, which is not in the store",
                    page.path
                ));
            }
            let shown = context! { app => app, page => page };
            self.write(&format!("{}index.html", page.path), "docs.html", shown)?;
        }
        Ok(notes)
    }

    fn store(&self, apps: &[App], registry: &Registry) -> Result<()> {
        let categories = store::categories(self.config, apps)?;
        let highlighted = registry.highlighted.as_deref();
        let highlight = apps.iter().find(|app| Some(app.id.as_str()) == highlighted);
        let highlight = highlight.or(apps.first());
        let is_grouped = apps.len() >= self.config.settings.categories_from;
        let shelves: &[Category] = if is_grouped { &categories } else { &[] };
        let blank = App::blank(self.config)?;
        let shared = context! { apps => apps, categories => shelves, blank => blank };
        let front = context! { highlight => highlight, category => (), ..shared.clone() };
        self.write("apps/index.html", "store.html", front)?;
        for category in shelves {
            let path = format!("apps/category/{}/index.html", category.id);
            let shown = context! { highlight => (), category => category, ..shared.clone() };
            self.write(&path, "store.html", shown)?;
        }
        for app in apps {
            let category = categories.iter().find(|one| one.id == app.category);
            let shown = context! { app => app, category => category, ..shared.clone() };
            self.write(&format!("apps/{}/index.html", app.id), "app.html", shown)?;
        }
        self.write("app/index.html", "new-app.html", shared)?;
        let signed = store::signed(self.config, apps, shelves, registry.generated_at)?;
        self.output.write("apps.json", &signed)
    }

    fn map(&self, apps: &[App]) -> String {
        let settings = &self.config.settings;
        let own = [settings.base.clone(), format!("{}apps/", settings.base)];
        let pages = own
            .into_iter()
            .chain(apps.iter().map(|app| app.url.clone()));
        let places: String = pages
            .map(|url| {
                format!(
                    "<url><loc>{}{}</loc></url>\n",
                    settings.address,
                    markup::escape(&url)
                )
            })
            .collect();
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{places}</urlset>\n"
        )
    }
}

#[cfg(test)]
mod tests;
