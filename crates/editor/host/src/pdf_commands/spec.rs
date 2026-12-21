pub(crate) struct Spec {
    pub id: &'static str,
    pub label: &'static str,
    pub location: &'static str,
    pub shortcut: &'static str,
    pub params: &'static str,
    pub edits: bool,
    pub class: &'static str,
}

pub(super) const fn spec(
    id: &'static str,
    label: &'static str,
    location: &'static str,
    shortcut: &'static str,
    params: &'static str,
    edits: bool,
    class: &'static str,
) -> Spec {
    Spec {
        id,
        label,
        location,
        shortcut,
        params,
        edits,
        class,
    }
}

pub(super) const PAGES_ONLY: &str = "{\"pages\": number[]}";
pub(super) const MARKUP: &str = "{ page?, quads?, color?, opacity?, time? }";
pub(super) const SHAPE: &str = "{ page, rect, color?, width?, fill?, opacity?, time? }";
