const PREFIX: &str = "plugin:";

#[must_use]
pub fn action_id(plugin: &str, kind: &str, action: &str) -> String {
    format!("{PREFIX}{plugin}:{kind}:{action}")
}

#[must_use]
pub fn parse_action(id: &str) -> Option<(&str, &str, &str)> {
    let mut parts = id.strip_prefix(PREFIX)?.split(':');
    let found = (parts.next()?, parts.next()?, parts.next()?);
    parts.next().is_none().then_some(found)
}

#[must_use]
pub fn names_plugins(actions: &[String]) -> bool {
    actions.iter().any(|action| action.starts_with(PREFIX))
}
