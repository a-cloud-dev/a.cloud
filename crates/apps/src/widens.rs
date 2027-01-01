use Widens::{Alone, Approved, Nowhere};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Widens {
    Alone,
    Approved,
    Nowhere,
}

pub const WIDENS: [(&str, Widens); 46] = [
    ("apps", Nowhere),
    ("author", Nowhere),
    ("begins", Alone),
    ("capabilities", Approved),
    ("category", Nowhere),
    ("changelog", Nowhere),
    ("config", Nowhere),
    ("connects", Approved),
    ("contributes", Nowhere),
    ("creates", Alone),
    ("database", Nowhere),
    ("dav", Alone),
    ("description", Nowhere),
    ("descriptions", Nowhere),
    ("entry", Nowhere),
    ("events", Nowhere),
    ("icon", Nowhere),
    ("id", Nowhere),
    ("jobs", Nowhere),
    ("lookups", Approved),
    ("min_acloud", Nowhere),
    ("name", Nowhere),
    ("names", Nowhere),
    ("network", Nowhere),
    ("notifications", Nowhere),
    ("opens", Alone),
    ("package_files", Nowhere),
    ("peers", Alone),
    ("ports", Approved),
    ("provides", Alone),
    ("readme", Nowhere),
    ("reads_all", Approved),
    ("resources", Nowhere),
    ("runtime", Nowhere),
    ("screenshots", Nowhere),
    ("secrets", Approved),
    ("servers", Approved),
    ("serves", Alone),
    ("signing", Approved),
    ("subscriptions", Approved),
    ("summaries", Nowhere),
    ("tools", Alone),
    ("version", Nowhere),
    ("video", Nowhere),
    ("webhooks", Alone),
    ("workers", Nowhere),
];

const SAYS: [(&str, &str); 9] = [
    ("begins", "Offer actions inside other apps"),
    ("creates", "Offer new files in the New menu"),
    ("dav", "Answer calendar and contact programs"),
    ("opens", "Open kinds of files"),
    ("peers", "See whether certain other apps are installed"),
    ("provides", "Offer functions to other apps"),
    ("serves", "Answer programs at addresses of its own"),
    ("tools", "Offer tools to assistants"),
    ("webhooks", "Be called by other services"),
];

pub(super) fn says(section: &str) -> &'static str {
    let known = SAYS.iter().find(|(name, _)| *name == section);
    known.map_or("Do more by itself", |(_, says)| says)
}

pub(super) fn alone() -> impl Iterator<Item = &'static str> {
    WIDENS
        .iter()
        .filter(|(_, widens)| *widens == Alone)
        .map(|(section, _)| *section)
}

#[cfg(test)]
mod tests {
    use super::{SAYS, alone};

    #[test]
    fn everything_an_app_does_by_itself_is_said_in_words() {
        assert!(alone().eq(SAYS.iter().map(|(section, _)| *section)));
    }
}
