use std::collections::{BTreeMap, BTreeSet};

use crate::error::{PluginError, Result};
use crate::manifest::PluginManifest;
use crate::served::{DAV_ROOT, covers, may_claim};
use crate::{PrincipalProperty, ServeSection};

const MAX_SERVES: usize = 16;
const MAX_WORDS: usize = 8;
const MAX_HREFS: usize = 4;
const MAX_NAME: usize = 60;
const MAX_NAMESPACE: usize = 200;
const USER: &str = "{user}";
const OWN_ADDRESSES: [&str; 2] = ["mailto:{email}", "principal:principals/users/{account}"];

pub(super) fn require_sound(manifest: &PluginManifest) -> Result<()> {
    let serves = &manifest.serves;
    let paths: Vec<&str> = serves.iter().map(|one| one.path.as_str()).collect();
    let distinct: BTreeSet<&&str> = paths.iter().collect();
    if serves.len() > MAX_SERVES || distinct.len() != paths.len() {
        return Err(refused("at most 16 [[serves]], each with its own path"));
    }
    if !serves.iter().all(|one| is_serve(manifest, one, &paths)) {
        return Err(refused(
            "each [[serves]] names a path below /{id of the app}, /remote.php/dav/ or \
             /.well-known/, has a name with `en` and redirects only to itself or /remote.php/dav/",
        ));
    }
    let Some(dav) = &manifest.dav else {
        return Ok(());
    };
    let is_sound = !serves.is_empty()
        && dav.compliance.len() <= MAX_WORDS
        && dav.compliance.iter().all(|word| is_word(word))
        && dav.principal.len() <= MAX_SERVES
        && are_distinct(&dav.principal)
        && dav.principal.iter().all(|one| is_property(one, &paths));
    if is_sound {
        Ok(())
    } else {
        Err(refused(
            "[dav] needs [[serves]], plain compliance words and principal properties \
             outside `DAV:` whose addresses lie in the app's own paths",
        ))
    }
}

fn is_name(names: &BTreeMap<String, String>) -> bool {
    names.contains_key("en")
        && names
            .values()
            .all(|name| (1..=MAX_NAME).contains(&name.chars().count()))
}

fn is_serve(manifest: &PluginManifest, serve: &ServeSection, paths: &[&str]) -> bool {
    let leads_home =
        |target: &String| target == &format!("{DAV_ROOT}/") || paths.contains(&target.as_str());
    may_claim(&manifest.id, &serve.path)
        && is_name(&serve.name)
        && serve.redirect.as_ref().is_none_or(leads_home)
}

fn is_word(word: &str) -> bool {
    (1..=MAX_NAME).contains(&word.len())
        && word
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn are_distinct(properties: &[PrincipalProperty]) -> bool {
    let distinct: BTreeSet<(&str, &str)> = properties
        .iter()
        .map(|one| (one.namespace.as_str(), one.name.as_str()))
        .collect();
    distinct.len() == properties.len()
}

fn is_property(property: &PrincipalProperty, paths: &[&str]) -> bool {
    let namespace = &property.namespace;
    let is_namespace = namespace.len() <= MAX_NAMESPACE
        && namespace != "DAV:"
        && (namespace.starts_with("urn:") || namespace.starts_with("http"))
        && namespace
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !b"<>\"'&".contains(&byte));
    let is_local = (1..=MAX_NAME).contains(&property.name.len())
        && property
            .name
            .starts_with(|first: char| first.is_ascii_alphabetic())
        && property
            .name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    let is_address = |href: &String| {
        OWN_ADDRESSES.contains(&href.as_str())
            || (is_template(href) && paths.iter().any(|claim| covers(claim, href)))
    };
    is_namespace
        && is_local
        && (1..=MAX_HREFS).contains(&property.href.len())
        && property.href.iter().all(is_address)
}

fn is_template(href: &str) -> bool {
    let filled = href.replace(USER, "u");
    crate::served::normalise(&filled).is_some()
        && filled
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/._-".contains(&byte))
}

fn refused(reason: &str) -> PluginError {
    PluginError::InvalidManifest(format!("paths an app answers: {reason}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn serve(path: &str) -> ServeSection {
        ServeSection {
            path: path.to_owned(),
            name: [("en".to_owned(), "Calendar sync".to_owned())].into(),
            redirect: None,
            post: false,
        }
    }

    fn property(namespace: &str, href: &str) -> PrincipalProperty {
        PrincipalProperty {
            namespace: namespace.to_owned(),
            name: "calendar-home-set".to_owned(),
            href: vec![href.to_owned()],
        }
    }

    const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
    const PATHS: [&str; 1] = ["/remote.php/dav/calendars"];

    #[test]
    fn a_principal_property_leads_into_the_apps_own_paths() {
        for href in [
            "/remote.php/dav/calendars/{user}/",
            "mailto:{email}",
            "principal:principals/users/{account}",
        ] {
            assert!(is_property(&property(CALDAV, href), &PATHS), "{href}");
        }
        for (namespace, href) in [
            ("DAV:", "/remote.php/dav/calendars/{user}/"),
            ("x\"><evil", "/remote.php/dav/calendars/{user}/"),
            (CALDAV, "/remote.php/dav/files/{user}/"),
            (CALDAV, "/remote.php/dav/calendars/../files/{user}/"),
            (CALDAV, "https://elsewhere.example/{user}/"),
            (CALDAV, "mailto:boss@example.org"),
            (CALDAV, "principal:principals/users/boss"),
            (CALDAV, "/remote.php/dav/calendars/{account}/"),
            (CALDAV, "/remote.php/dav/calendars/<x>/"),
        ] {
            assert!(!is_property(&property(namespace, href), &PATHS), "{href}");
        }
    }

    #[test]
    fn a_redirect_leads_only_to_the_apps_paths_or_to_discovery() {
        let manifest = PluginManifest::parse_component_toml(
            "id = 'calendar'\nname = 'Calendar'\nversion = '1.0.0'\nruntime = 'component'\nentry = 'component.wasm'\n",
        )
        .expect("a manifest");
        for (target, is_allowed) in [
            ("/remote.php/dav/", true),
            ("/remote.php/dav/calendars", true),
            ("/login", false),
            ("https://elsewhere.example/", false),
        ] {
            let redirected = ServeSection {
                redirect: Some(target.to_owned()),
                ..serve("/.well-known/notes")
            };
            let found = is_serve(&manifest, &redirected, &PATHS);
            assert_eq!(found, is_allowed, "{target}");
        }
    }
}
