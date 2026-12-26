use crate::{Entry, Node, Permissions, Person};

pub fn sample(is_dir: bool, bits: i32) -> Entry {
    let mime = if is_dir {
        "httpd/unix-directory"
    } else {
        "text/plain"
    };
    Entry {
        node: Node {
            id: 7,
            owner_id: 1,
            parent_id: Some(1),
            name: "a b".to_owned(),
            is_dir,
            size: 12,
            mime: mime.to_owned(),
            blob: (!is_dir).then(|| "0".repeat(64)),
            etag: "abc".to_owned(),
            mtime: 1_136_214_245,
            created_at: 0,
            trashed_at: None,
            checksum: None,
        },
        name: "a b".to_owned(),
        permissions: Permissions::from_bits(bits),
        owner: Person {
            id: 1,
            username: "alice".to_owned(),
            name: "Alice <A>".to_owned(),
        },
        modified_by: None,
        is_mount: false,
        is_starred: true,
        is_shared: false,
        has_preview: false,
        team_id: None,
    }
}
