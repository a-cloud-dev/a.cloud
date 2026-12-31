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

pub(super) fn alone() -> impl Iterator<Item = &'static str> {
    WIDENS
        .iter()
        .filter(|(_, widens)| *widens == Alone)
        .map(|(section, _)| *section)
}
