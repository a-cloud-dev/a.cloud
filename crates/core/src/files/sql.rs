use std::sync::LazyLock;

const FRAGMENTS: [(&str, &str); 12] = [
    (
        "{{node_columns}}",
        include_str!("../../sql/fragments/node_columns.sql"),
    ),
    (
        "{{entry_one}}",
        include_str!("../../sql/fragments/entry_one.sql"),
    ),
    (
        "{{entry_many}}",
        include_str!("../../sql/fragments/entry_many.sql"),
    ),
    (
        "{{entry_plain}}",
        include_str!("../../sql/fragments/entry_plain.sql"),
    ),
    (
        "{{applicable}}",
        include_str!("../../sql/fragments/applicable.sql"),
    ),
    (
        "{{is_mount}}",
        include_str!("../../sql/fragments/is_mount.sql"),
    ),
    (
        "{{access_bits}}",
        include_str!("../../sql/fragments/access_bits.sql"),
    ),
    (
        "{{my_shares}}",
        include_str!("../../sql/fragments/my_shares.sql"),
    ),
    (
        "{{mounts_select}}",
        include_str!("../../sql/fragments/mounts_select.sql"),
    ),
    (
        "{{share_select}}",
        include_str!("../../sql/fragments/share_select.sql"),
    ),
    (
        "{{live_link}}",
        include_str!("../../sql/fragments/live_link.sql"),
    ),
    (
        "{{inside_link}}",
        include_str!("../../sql/fragments/inside_link.sql"),
    ),
];

const MAX_NESTING: usize = 4;

pub(crate) fn assemble(source: &str) -> String {
    let mut text = source.to_owned();
    for _ in 0..MAX_NESTING {
        if !text.contains("{{") {
            break;
        }
        text = FRAGMENTS
            .iter()
            .fold(text, |text, (placeholder, fragment)| {
                text.replace(placeholder, fragment.trim_end())
            });
    }
    text
}

macro_rules! query {
    ($name:ident, $file:literal) => {
        pub(crate) static $name: LazyLock<String> =
            LazyLock::new(|| assemble(include_str!(concat!("../../sql/files/", $file))));
    };
}

query!(FIND, "find.sql");
query!(READERS, "readers.sql");
query!(ROOT, "root.sql");
query!(CHILDREN, "children.sql");
query!(CHILDREN_LIGHT, "children_light.sql");
query!(CHILDREN_PAGE, "children_page.sql");
query!(CHILDREN_BY_IDS, "children_by_ids.sql");
query!(MOUNTS, "mounts.sql");
query!(WALK_FROM_ROOT, "walk_from_root.sql");
query!(WALK_FROM_NODE, "walk_from_node.sql");
query!(ANCESTORS, "ancestors.sql");
query!(RECENT, "recent.sql");
query!(TRASHED, "trashed.sql");
query!(TEAM_TRASHED, "team_trashed.sql");
query!(STARRED, "starred.sql");
query!(SEARCH, "search.sql");
query!(USAGE, "usage.sql");
query!(UPLOAD_LIMIT, "upload_limit.sql");
query!(MOUNT_STATE, "mount_state.sql");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_query_is_fully_assembled() {
        for query in [
            &FIND,
            &READERS,
            &ROOT,
            &CHILDREN,
            &CHILDREN_LIGHT,
            &CHILDREN_PAGE,
            &CHILDREN_BY_IDS,
            &MOUNTS,
            &WALK_FROM_ROOT,
            &WALK_FROM_NODE,
            &ANCESTORS,
            &RECENT,
            &TRASHED,
            &TEAM_TRASHED,
            &STARRED,
            &SEARCH,
            &USAGE,
            &UPLOAD_LIMIT,
            &MOUNT_STATE,
        ] {
            assert!(!query.contains("{{"), "{}", query.as_str());
        }
    }
}
