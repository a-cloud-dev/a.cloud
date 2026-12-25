use blake3::Hash;

const PURPOSE: &str = "a.cloud 2026-12-25 pass of a person for the files of one plugin edition";
const MARK: char = '~';

fn signature(key: &str, (plugin, assets): (&str, &str), user: i64) -> Hash {
    let key = blake3::derive_key(PURPOSE, key.as_bytes());
    let signed = [plugin, assets, &user.to_string()].join("\0");
    blake3::keyed_hash(&key, signed.as_bytes())
}

pub fn add(folder: &str, key: &str, edition: (&str, &str), user: i64) -> String {
    let signature = signature(key, edition, user).to_hex();
    format!("{folder}{MARK}{user}.{signature}")
}

pub fn split(folder: &str) -> (&str, Option<&str>) {
    match folder.split_once(MARK) {
        Some((folder, pass)) => (folder, Some(pass)),
        None => (folder, None),
    }
}

pub fn holder(pass: &str, key: &str, edition: (&str, &str)) -> Option<i64> {
    let (user, given) = pass.split_once('.')?;
    let user = user.parse().ok()?;
    let given = Hash::from_hex(given).ok()?;
    (signature(key, edition, user) == given).then_some(user)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDITION: (&str, &str) = ("chat", "abc");

    #[test]
    fn a_pass_names_its_person_for_one_edition_of_one_app() {
        let folder = add("sealed", "key", EDITION, 7);
        let (plain, pass) = split(&folder);
        let pass = pass.unwrap_or_default();

        assert_eq!(plain, "sealed");
        assert_eq!(holder(pass, "key", EDITION), Some(7));
        for (key, edition) in [
            ("other", EDITION),
            ("key", ("notes", "abc")),
            ("key", ("chat", "abd")),
        ] {
            assert_eq!(holder(pass, key, edition), None);
        }
        assert_eq!(holder(&pass.replacen('7', "8", 1), "key", EDITION), None);
        assert_eq!(holder("7.", "key", EDITION), None);
        assert_eq!(split("sealed"), ("sealed", None));
    }
}
