type SuitePluginEntry = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
);

const SUITE_PLUGINS: [SuitePluginEntry; 2] = include!("suite_plugins.in");

pub(crate) struct SuiteApp {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) category: &'static str,
    pub(crate) description: &'static str,
    pub(crate) version: &'static str,
    pub(crate) icon: &'static str,
    pub(crate) screenshots: &'static [&'static str],
    pub(crate) home: Option<&'static str>,
}

pub(crate) fn suite_listing(id: &str) -> Option<&'static str> {
    match id {
        "wiki" => Some(include_str!("../../../resources/listings/wiki.toml")),
        "projects" => Some(include_str!("../../../resources/listings/projects.toml")),
        _ => None,
    }
}

pub(crate) fn suite_apps() -> impl Iterator<Item = SuiteApp> {
    SUITE_PLUGINS.iter().map(
        |&(id, name, category, description, version, icon, screenshots, _, _, home)| SuiteApp {
            id,
            name,
            category,
            description,
            version,
            icon,
            screenshots,
            home,
        },
    )
}
