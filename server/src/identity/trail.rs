use acloud_api::{ROUTES, Trail};

const STATELESS_ROOT: &str = "/index.php/";
const OCS_ROOT: &str = "/ocs/";

pub struct Matched {
    pub action: &'static str,
    pub object: &'static str,
    pub id: String,
    pub stateless: bool,
    pub refusals_only: bool,
}

pub fn find(method: &str, path: &str) -> Option<Matched> {
    ROUTES
        .iter()
        .filter(|route| route.method == method)
        .find_map(|route| {
            let (action, object, refusals_only) = match route.trail? {
                Trail::ByRoute { action, object } => (action, object, false),
                Trail::ByCore {
                    action,
                    refused_on: Some(object),
                } => (action, object, true),
                _ => return None,
            };
            let id = first_parameter(route.path, path)?;
            Some(Matched {
                action,
                object,
                id,
                stateless: path.starts_with(STATELESS_ROOT) || path.starts_with(OCS_ROOT),
                refusals_only,
            })
        })
}

fn first_parameter(pattern: &str, path: &str) -> Option<String> {
    let mut found = path.trim_matches('/').split('/');
    let mut parameter = "";
    for wanted in pattern.trim_matches('/').split('/') {
        let segment = found.next()?;
        if wanted.starts_with('{') {
            if parameter.is_empty() {
                parameter = segment;
            }
        } else if wanted != segment {
            return None;
        }
    }
    found.next().is_none().then(|| parameter.to_owned())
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
}
