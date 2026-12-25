use crate::files::{Entry, Node, Permissions};

pub fn sample(is_dir: bool, bits: i32) -> Entry {
    Entry {
        node: Node {
            id: 7,
            owner_id: 1,
            parent_id: Some(1),
            name: "a b".to_owned(),
            is_dir,
            size: 12,
            mime: if is_dir {
                "httpd/unix-directory"
            } else {
                "text/plain"
            }
            .to_owned(),
            blob: (!is_dir).then(|| "0".repeat(64)),
            etag: "abc".to_owned(),
            mtime: 1_136_214_245,
            created_at: 0,
            trashed_at: None,
            checksum: None,
            modified_by: None,
        },
        name: "a b".to_owned(),
        permissions: Permissions::from_bits(bits),
        owner_username: "alice".to_owned(),
        owner_name: "Alice <A>".to_owned(),
        modified_by_name: None,
        modified_by_username: None,
        is_mount: false,
        is_starred: true,
        is_shared: false,
        has_preview: false,
        team_id: None,
    }
}
