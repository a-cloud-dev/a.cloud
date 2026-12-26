pub struct Rule {
    pub method: &'static str,
    pub pattern: &'static str,
    pub action: &'static str,
    pub object: &'static str,
}

mod admin;

pub fn rules() -> impl Iterator<Item = &'static Rule> {
    SESSION_RULES.iter().chain(admin::RULES)
}

const OCS_ROOTS: [&str; 4] = [
    "/index.php/ocs/v1.php",
    "/index.php/ocs/v2.php",
    "/ocs/v1.php",
    "/ocs/v2.php",
];

const fn rule(
    method: &'static str,
    pattern: &'static str,
    action: &'static str,
    object: &'static str,
) -> Rule {
    Rule {
        method,
        pattern,
        action,
        object,
    }
}

const SESSION_RULES: &[Rule] = &[
    rule("POST", "/files/{id}/shares", "share.create", "file"),
    rule("PUT", "/shares/{id}", "share.update", "share"),
    rule("DELETE", "/shares/{id}", "share.delete", "share"),
    rule(
        "POST",
        "/apps/files_sharing/api/v1/shares",
        "share.create",
        "file",
    ),
    rule(
        "PUT",
        "/apps/files_sharing/api/v1/shares/{id}",
        "share.update",
        "share",
    ),
    rule(
        "DELETE",
        "/apps/files_sharing/api/v1/shares/{id}",
        "share.delete",
        "share",
    ),
    rule(
        "POST",
        "/account/apps",
        "app_password.create",
        "app_password",
    ),
    rule(
        "DELETE",
        "/account/apps/{id}",
        "app_password.revoke",
        "app_password",
    ),
    rule(
        "DELETE",
        "/account/apps",
        "app_password.revoke_all",
        "app_password",
    ),
    rule(
        "GET",
        "/core/getapppassword",
        "app_password.create",
        "app_password",
    ),
    rule(
        "DELETE",
        "/core/apppassword",
        "app_password.revoke",
        "app_password",
    ),
    rule(
        "POST",
        "/login/flow/{token}",
        "app_password.grant",
        "client",
    ),
    rule(
        "POST",
        "/index.php/login/v2/poll",
        "app_password.create",
        "client",
    ),
    rule("POST", "/login/v2/poll", "app_password.create", "client"),
    rule(
        "PUT",
        "/account/password",
        "account.password.change",
        "user",
    ),
    rule(
        "PUT",
        "/account/security/totp",
        "two_factor.totp.enable",
        "user",
    ),
    rule(
        "DELETE",
        "/account/security/totp",
        "two_factor.totp.disable",
        "user",
    ),
    rule(
        "POST",
        "/account/security/recovery-codes",
        "two_factor.recovery.regenerate",
        "user",
    ),
    rule(
        "POST",
        "/account/security/passkeys",
        "two_factor.passkey.add",
        "user",
    ),
    rule(
        "DELETE",
        "/account/security/passkeys/{id}",
        "two_factor.passkey.remove",
        "passkey",
    ),
    rule(
        "DELETE",
        "/account/identities/{id}",
        "sso.identity.unlink",
        "identity",
    ),
    rule("POST", "/account/sso/confirm", "sso.identity.link", "user"),
    rule("DELETE", "/account/sessions/{id}", "session.end", "session"),
    rule("DELETE", "/account/sessions", "session.end_others", "user"),
];

pub const RECORDED_BY_THE_CORE: [(&str, &str); 11] = [
    (
        "PUT /admin/plugins/{id}/component-servers",
        "component.server.approve",
    ),
    (
        "PUT /admin/plugins/{id}/component-servers/network",
        "component.server.approve",
    ),
    (
        "DELETE /admin/plugins/{id}/component-servers",
        "component.server.remove",
    ),
    ("PUT /admin/apps/{id}/opens", "component.open_default"),
    ("PUT /admin/search/settings", "search.embeddings.configure"),
    ("PUT /admin/settings", "instance.settings.update"),
    ("POST /admin/settings/logo", "instance.logo.set"),
    ("DELETE /admin/settings/logo", "instance.logo.remove"),
    ("POST /admin/iam/rules", "iam.rule.create"),
    ("PUT /admin/iam/rules/{id}", "iam.rule.update"),
    ("DELETE /admin/iam/rules/{id}", "iam.rule.delete"),
];

pub struct Matched {
    pub action: &'static str,
    pub object: &'static str,
    pub id: String,
    pub stateless: bool,
}

fn is_stateless(path: &str) -> bool {
    OCS_ROOTS.iter().any(|root| path.starts_with(root)) || path.starts_with("/index.php/")
}

pub fn find(method: &str, path: &str) -> Option<Matched> {
    let stateless = is_stateless(path);
    let path = OCS_ROOTS
        .iter()
        .find_map(|root| path.strip_prefix(root))
        .unwrap_or(path);
    rules()
        .filter(|rule| rule.method == method)
        .find_map(|rule| {
            segments_match(rule.pattern, path).map(|id| Matched {
                action: rule.action,
                object: rule.object,
                id,
                stateless,
            })
        })
}

fn segments_match(pattern: &str, path: &str) -> Option<String> {
    let pattern: Vec<&str> = pattern.trim_matches('/').split('/').collect();
    let path: Vec<&str> = path.trim_matches('/').split('/').collect();
    if pattern.len() != path.len() {
        return None;
    }
    let mut id = String::new();
    for (wanted, found) in pattern.iter().zip(&path) {
        if wanted.starts_with('{') {
            if id.is_empty() {
                (*found).clone_into(&mut id);
            }
        } else if wanted != found {
            return None;
        }
    }
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_web_and_ocs_paths_and_carries_the_first_parameter() {
        let share = find("POST", "/files/42/shares").expect("share");
        assert_eq!((share.action, share.id.as_str()), ("share.create", "42"));
        let ocs = find("POST", "/ocs/v2.php/apps/files_sharing/api/v1/shares").expect("ocs");
        assert_eq!(ocs.action, "share.create");
        let nested = find(
            "DELETE",
            "/index.php/ocs/v1.php/apps/files_sharing/api/v1/shares/9",
        )
        .expect("nested");
        assert_eq!((nested.action, nested.id.as_str()), ("share.delete", "9"));
        assert!(find("GET", "/files/42/shares").is_none());
        assert!(find("DELETE", "/admin/users/1/other").is_none());
    }

    fn requests() -> Vec<(&'static str, String)> {
        acloud_api::ROUTES
            .iter()
            .flat_map(|route| ["GET", route.method].map(|method| (method, route.path)))
            .map(|(method, path)| (method, path.replace(['{', '}'], "")))
            .collect()
    }

    #[test]
    fn the_contract_says_what_the_list_said() {
        use acloud_api::Trail;
        let mut seen = 0;
        for (method, path) in requests() {
            let old = find(method, &path).map(|found| {
                seen += 1;
                (found.action, found.object, found.id, found.stateless)
            });
            let new = acloud_api::ROUTES
                .iter()
                .filter(|route| route.method == method)
                .find_map(|route| {
                    let Some(Trail::ByRoute { action, object }) = route.trail else {
                        return None;
                    };
                    let id = segments_match(route.path, &path)?;
                    Some((action, object, id, is_stateless(&path)))
                });
            assert_eq!(new, old, "{method} {path}");
        }
        let by_core: Vec<(String, &str)> = acloud_api::ROUTES
            .iter()
            .filter_map(|route| match route.trail {
                Some(Trail::ByCore { action }) => {
                    Some((format!("{} {}", route.method, route.path), action))
                }
                _ => None,
            })
            .collect();
        assert_eq!(by_core.len(), RECORDED_BY_THE_CORE.len());
        for (route, action) in RECORDED_BY_THE_CORE {
            assert!(by_core.contains(&(route.to_owned(), action)), "{route}");
        }
        assert!(seen >= rules().count(), "{seen}");
    }

    const CHANGES_NOTHING: [&str; 4] = [
        "/admin/ai/test",
        "/admin/iam/check",
        "/admin/iam/who-can",
        "/admin/sending/test",
    ];

    fn changing_admin_routes() -> Vec<String> {
        include_str!("../../../crates/api/routes.toml")
            .lines()
            .filter_map(|line| line.strip_prefix('"')?.split_once('"'))
            .map(|(key, _)| key.to_owned())
            .filter(|key| {
                key.split_once(' ').is_some_and(|(method, path)| {
                    method != "GET"
                        && (path.starts_with("/admin") || path.starts_with("/store"))
                        && !CHANGES_NOTHING.contains(&path)
                })
            })
            .collect()
    }

    #[test]
    fn every_change_by_an_administrator_is_recorded() {
        let routes = changing_admin_routes();
        assert!(routes.len() > 40, "{routes:?}");
        let missing: Vec<&String> = routes
            .iter()
            .filter(|key| {
                let is_excused = |(route, _): &(&str, &str)| route == key;
                !RECORDED_BY_THE_CORE.iter().any(is_excused)
            })
            .filter(|key| {
                key.split_once(' ')
                    .is_none_or(|(method, path)| find(method, path).is_none())
            })
            .collect();
        assert!(missing.is_empty(), "{missing:#?}");
    }
}
