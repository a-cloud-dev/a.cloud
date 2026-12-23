use super::{Entry, Node, Permissions};

#[derive(sqlx::FromRow)]
pub(crate) struct EntryRow {
    #[sqlx(flatten)]
    pub node: Node,
    pub entry_name: String,
    pub permissions: i32,
    pub owner_username: String,
    pub owner_name: String,
    pub modified_by_name: Option<String>,
    pub modified_by_username: Option<String>,
    pub is_mount: bool,
    pub is_starred: bool,
    pub is_shared: bool,
    pub has_preview: bool,
    pub team_id: Option<i64>,
}

#[derive(sqlx::FromRow)]
pub(crate) struct ChildRow {
    #[sqlx(flatten)]
    pub row: EntryRow,
    pub kind: i16,
    pub sharer_username: Option<String>,
    pub clashes: Option<Vec<String>>,
}

impl EntryRow {
    pub(crate) fn into_entry(self) -> Entry {
        Entry {
            node: self.node,
            name: self.entry_name,
            permissions: Permissions::from_bits(self.permissions),
            owner_username: self.owner_username,
            owner_name: self.owner_name,
            modified_by_name: self.modified_by_name,
            modified_by_username: self.modified_by_username,
            is_mount: self.is_mount,
            is_starred: self.is_starred,
            is_shared: self.is_shared,
            has_preview: self.has_preview,
            team_id: self.team_id,
        }
    }
}

impl ChildRow {
    pub(crate) const fn is_mount(&self) -> bool {
        self.kind == 1
    }
}
