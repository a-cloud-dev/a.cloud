use percent_encoding::percent_decode_str;

pub const SERVE_CAPABILITY: &str = "serve";
pub const DAV_ROOT: &str = "/remote.php/dav";

const MAX_PATH: usize = 2048;
const MAX_SEGMENTS: usize = 64;

pub const CORE_ROOTS: [&str; 55] = [
    "_matrix",
    "account",
    "admin",
    "ai",
    "apps",
    "audit",
    "auth",
    "autodiscover",
    "avatar",
    "avatars",
    "broadcasting",
    "build",
    "cloud",
    "core",
    "files",
    "groups",
    "health",
    "home",
    "hooks",
    "iam",
    "index.php",
    "instance",
    "invitations",
    "invite",
    "livekit",
    "login",
    "logout",
    "mail",
    "mcp",
    "network",
    "notifications",
    "ocs",
    "permissions",
    "plugin-assets",
    "plugin-calls",
    "plugin-mail",
    "plugin-realm",
    "plugin-surface",
    "plugins",
    "remote.php",
    "s",
    "search",
    "security",
    "settings",
    "setup",
    "share-targets",
    "shares",
    "sso",
    "status.php",
    "storage",
    "store",
    "team-folders",
    "up",
    "users",
    "versions",
];
const CORE_COLLECTIONS: [&str; 7] = [
    "comments",
    "files",
    "principals",
    "systemtags",
    "trashbin",
    "uploads",
    "versions",
];
const CORE_WELL_KNOWN: [&str; 8] = [
    "acme-challenge",
    "matrix",
    "nodeinfo",
    "oauth-authorization-server",
    "oauth-protected-resource",
    "openid-configuration",
    "security.txt",
    "webfinger",
];

const SERVED_BY_THE_CORE_FOR_NOW: [&str; 4] = [
    "/.well-known/caldav",
    "/.well-known/carddav",
    "/remote.php/dav/addressbooks",
    "/remote.php/dav/calendars",
];

#[must_use]
pub fn normalise(path: &str) -> Option<String> {
    let rest = path.strip_prefix('/')?;
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    if path.len() > MAX_PATH || rest.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(rest.len() + 1);
    for (index, raw) in rest.split('/').enumerate() {
        let segment = percent_decode_str(raw).decode_utf8().ok()?;
        let climbs = segment == "." || segment == "..";
        let splits = segment.contains(['/', '\\']) || segment.chars().any(char::is_control);
        if index >= MAX_SEGMENTS || segment.is_empty() || climbs || splits {
            return None;
        }
        out.push('/');
        out.push_str(&segment);
    }
    Some(out)
}

#[must_use]
pub fn covers(claim: &str, path: &str) -> bool {
    path.strip_prefix(claim)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[must_use]
pub fn may_claim(plugin: &str, claim: &str) -> bool {
    let is_plain = |segment: &str| {
        !segment.is_empty()
            && segment != "."
            && segment != ".."
            && segment.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
            })
    };
    let Some(segments) = claim.strip_prefix('/') else {
        return false;
    };
    let segments: Vec<&str> = segments.split('/').collect();
    let is_held = SERVED_BY_THE_CORE_FOR_NOW
        .iter()
        .any(|held| covers(held, claim));
    if is_held || claim.len() > MAX_PATH || !segments.iter().all(|one| is_plain(one)) {
        return false;
    }
    match segments.as_slice() {
        ["remote.php", "dav", word, ..] => !CORE_COLLECTIONS.contains(word),
        [".well-known", word] => !CORE_WELL_KNOWN.contains(word),
        [root, ..] => *root == plugin && !CORE_ROOTS.contains(root),
        [] => false,
    }
}

#[must_use]
pub fn could_be_claimed(path: &str) -> bool {
    let mut segments = path.split('/').skip(1);
    match (segments.next(), segments.next(), segments.next()) {
        (Some("remote.php"), Some("dav"), Some(word)) => !CORE_COLLECTIONS.contains(&word),
        (Some(".well-known"), Some(word), _) => !CORE_WELL_KNOWN.contains(&word),
        (Some(root), _, _) => root != ".well-known" && !CORE_ROOTS.contains(&root),
        (None, _, _) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_read_once_and_never_climbs() {
        assert_eq!(normalise("/a/b/").as_deref(), Some("/a/b"));
        assert_eq!(normalise("/a%20b").as_deref(), Some("/a b"));
        assert_eq!(normalise("/a/%252e%252e").as_deref(), Some("/a/%2e%2e"));
        for path in [
            "",
            "a",
            "/",
            "//a",
            "/a//b",
            "/a/..",
            "/a/%2e%2e/b",
            "/a/%2E/b",
            "/a%2fb",
            "/a%5cb",
            "/a\\b",
            "/a%00",
            "/a%ff",
        ] {
            assert_eq!(normalise(path), None, "{path}");
        }
    }

    #[test]
    fn a_claim_covers_itself_and_what_is_below_it_and_nothing_beside_it() {
        assert!(covers("/notes", "/notes"));
        assert!(covers("/notes", "/notes/1"));
        assert!(!covers("/notes", "/notesx"));
        assert!(!covers("/notes", "/Notes/1"));
    }

    #[test]
    fn only_the_three_open_places_can_be_claimed() {
        for claim in [
            "/notes",
            "/notes/sync",
            "/remote.php/dav/notes",
            "/remote.php/dav/notes/users",
            "/.well-known/notes",
        ] {
            assert!(may_claim("notes", claim), "{claim}");
        }
        for claim in [
            "/",
            "/other",
            "/notes/../login",
            "/Notes",
            "/notes/",
            "/remote.php",
            "/remote.php/dav",
            "/remote.php/dav/files",
            "/remote.php/dav/principals/users",
            "/remote.php/dav/uploads",
            "/remote.php/webdav",
            "/.well-known",
            "/.well-known/webfinger",
            "/.well-known/caldav/deeper",
        ] {
            assert!(!may_claim("notes", claim), "{claim}");
        }
    }

    #[test]
    fn calendars_and_contacts_stay_with_the_core_while_it_serves_them() {
        for claim in [
            "/.well-known/caldav",
            "/.well-known/carddav",
            "/remote.php/dav/addressbooks",
            "/remote.php/dav/addressbooks/users",
            "/remote.php/dav/calendars",
            "/remote.php/dav/calendars/alice",
        ] {
            assert!(!may_claim("calendar", claim), "{claim}");
        }
    }

    #[test]
    fn what_the_core_owns_is_never_looked_up() {
        for path in [
            "/files",
            "/login",
            "/remote.php/dav",
            "/remote.php/dav/files/a",
        ] {
            assert!(!could_be_claimed(path), "{path}");
        }
        for path in [
            "/notes/1",
            "/remote.php/dav/calendars",
            "/.well-known/caldav",
        ] {
            assert!(could_be_claimed(path), "{path}");
        }
    }

    #[test]
    fn no_app_takes_a_root_of_the_core_by_its_name() {
        for root in CORE_ROOTS {
            assert!(!may_claim(root, &format!("/{root}")), "{root}");
        }
    }
}
