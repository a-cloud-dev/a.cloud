use acloud_plugins::RegistryPackageEntry;
use acloud_plugins::offers::is_beyond;
use semver::Version;

fn is_early(version: &str) -> bool {
    Version::parse(version).is_ok_and(|version| !version.pre.is_empty())
}

fn fits(entry: &RegistryPackageEntry) -> bool {
    entry
        .min_acloud
        .as_deref()
        .is_none_or(|needed| !is_beyond(needed))
}

pub(crate) fn best_of<'a>(
    newest_first: impl Iterator<Item = &'a RegistryPackageEntry> + Clone,
    installed: Option<&str>,
    is_usable: impl Fn(&RegistryPackageEntry) -> bool,
) -> Option<&'a RegistryPackageEntry> {
    let has_finished = newest_first.clone().any(|entry| !is_early(&entry.version));
    let takes_early = !has_finished || installed.is_some_and(is_early);
    let open: Vec<&RegistryPackageEntry> = newest_first
        .filter(|entry| is_usable(entry) && (takes_early || !is_early(&entry.version)))
        .collect();
    open.iter()
        .find(|entry| fits(entry))
        .or_else(|| open.first())
        .copied()
}
