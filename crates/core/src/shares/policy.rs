pub(crate) const LINKS_ON: &str = "links.enabled";
pub(crate) const LINK_EXPIRY: &str = "links.expiry_days";
pub(crate) const LINK_PASSWORD: &str = "links.password_required";

pub(crate) fn link_expiry_days(stored: Option<&str>) -> i64 {
    stored.map_or(0, |text| {
        let days = text.parse::<i64>().ok();
        days.filter(|days| (0..=3650).contains(days)).unwrap_or(1)
    })
}

pub(crate) fn link_needs_password(stored: Option<&str>) -> bool {
    stored.is_some_and(|text| text != "false")
}

pub(crate) fn links_are_enabled(stored: Option<&str>) -> bool {
    stored.is_none_or(|text| text == "true")
}
