use acloud_core::files::{Entry, Permissions};

pub(crate) fn dav_permissions(entry: &Entry) -> String {
    let permissions = entry.permissions;
    let mut text = String::with_capacity(8);
    if entry.is_mount {
        text.push('S');
    }
    if permissions.allows(Permissions::SHARE) {
        text.push('R');
    }
    text.push('G');
    if permissions.allows(Permissions::DELETE) {
        text.push('D');
    }
    if permissions.allows(Permissions::UPDATE) {
        text.push_str("NV");
        if !entry.node.is_dir {
            text.push('W');
        }
    }
    if entry.node.is_dir && permissions.allows(Permissions::CREATE) {
        text.push_str("CK");
    }
    text
}

pub(crate) fn share_permissions(entry: &Entry) -> i32 {
    let bits = entry.permissions.bits();
    if entry.node.is_dir {
        bits
    } else {
        bits & !(Permissions::CREATE.bits() | Permissions::DELETE.bits())
    }
}

#[cfg(test)]
mod tests {
    use acloud_core::testing::entry::sample;

    use super::*;

    #[test]
    fn permission_strings_follow_davutil() {
        assert_eq!(dav_permissions(&with(true, 31)), "RGDNVCK");
        assert_eq!(dav_permissions(&with(false, 31)), "RGDNVW");
        assert_eq!(dav_permissions(&with(false, 1)), "G");
        assert_eq!(dav_permissions(&with(true, 1)), "G");
        assert_eq!(dav_permissions(&with(false, 0)), "G");
        let mut shared = with(true, 15);
        shared.is_mount = true;
        assert_eq!(dav_permissions(&shared), "SGDNVCK");
    }

    #[test]
    fn share_permissions_strip_file_bits() {
        assert_eq!(share_permissions(&with(false, 31)), 19);
        assert_eq!(share_permissions(&with(true, 31)), 31);
    }

    fn with(is_dir: bool, bits: i32) -> Entry {
        let mut entry = sample(is_dir, 31);
        entry.permissions = Permissions::from_bits(bits);
        entry
    }
}
