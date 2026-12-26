use unicode_normalization::UnicodeNormalization;

use acloud_base::{Error, Result};

const MAX_NAME_BYTES: usize = 250;
const MAX_SUFFIX_ATTEMPTS: usize = 50;
const MAX_NUMBER: usize = 500;
pub const FORBIDDEN_NAMES: [&str; 1] = [".htaccess"];
pub const FORBIDDEN_EXTENSIONS: [&str; 2] = [".filepart", ".part"];
pub const FORBIDDEN_CHARACTERS: [&str; 2] = ["/", "\\"];

pub fn normalize(name: &str) -> String {
    name.nfc().collect()
}

pub fn normalize_all(path: &[String]) -> Vec<String> {
    path.iter().map(|segment| normalize(segment)).collect()
}

pub fn validate_name(name: &str) -> Result<String> {
    let name = normalize(name);
    if name.trim().is_empty() || name.len() > MAX_NAME_BYTES {
        return Err(Error::invalid("name", "use 1 to 250 bytes"));
    }
    if name == "." || name == ".." {
        return Err(Error::invalid("name", "a dot is not a name"));
    }
    if name.contains(['/', '\\']) {
        return Err(Error::invalid("name", "slashes are not allowed"));
    }
    if is_forbidden(&name) {
        return Err(Error::invalid("name", "forbidden name"));
    }
    if name.chars().any(char::is_control) {
        return Err(Error::invalid("name", "control characters are not allowed"));
    }
    Ok(name)
}

fn is_forbidden(name: &str) -> bool {
    let lower = name.to_lowercase();
    FORBIDDEN_NAMES.contains(&lower.as_str())
        || FORBIDDEN_EXTENSIONS
            .iter()
            .any(|extension| lower.ends_with(extension))
}

pub fn validate_checksum(checksum: Option<&str>) -> Result<()> {
    let Some(checksum) = checksum else {
        return Ok(());
    };
    let is_valid = checksum.split_once(':').is_some_and(|(algorithm, digest)| {
        (1..=16).contains(&algorithm.len())
            && algorithm
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-')
            && (1..=128).contains(&digest.len())
            && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    });
    if is_valid {
        Ok(())
    } else {
        Err(Error::invalid("checksum", "use ALGORITHM:hexdigest"))
    }
}

pub fn with_suffix(base: &str, suffix: &str) -> String {
    let room = MAX_NAME_BYTES.saturating_sub(suffix.len());
    let mut end = base.len().min(room);
    while !base.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{suffix}", &base[..end])
}

pub fn numbered(name: &str, has_ending: bool) -> Vec<String> {
    let (stem, ending) = match name.rfind('.') {
        Some(dot) if has_ending && dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    let mut candidates = vec![name.to_owned()];
    candidates
        .extend((1..=MAX_NUMBER).map(|number| with_suffix(stem, &format!(" ({number}){ending}"))));
    candidates
}

pub fn restored_candidates(base: &str) -> Vec<String> {
    let mut candidates = vec![base.to_owned(), with_suffix(base, " (restored)")];
    candidates.extend(
        (2..=MAX_SUFFIX_ATTEMPTS).map(|number| with_suffix(base, &format!(" (restored) {number}"))),
    );
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_the_names_nextcloud_forbids_in_any_case() {
        for bad in [
            ".htaccess",
            ".HTACCESS",
            "movie.part",
            "movie.PART",
            "x.filepart",
            "a.FilePart",
        ] {
            assert!(validate_name(bad).is_err(), "{bad:?}");
        }
        for good in [
            ".htaccess2",
            "part",
            "partial.txt",
            "a.part.txt",
            "my.parts",
        ] {
            assert!(validate_name(good).is_ok(), "{good:?}");
        }
    }

    #[test]
    fn rejects_dots_slashes_controls_and_long_names() {
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            "a\\b",
            "a\nb",
            "a\0b",
            &"x".repeat(251),
        ] {
            assert!(validate_name(bad).is_err(), "{bad:?}");
        }
        for good in [
            "a",
            "a b",
            "..a",
            "a..",
            "a.",
            "a ",
            "a\u{200b}b",
            "a\u{202e}b",
            &"x".repeat(250),
            "ü",
        ] {
            assert!(validate_name(good).is_ok(), "{good:?}");
        }
    }

    #[test]
    fn names_are_normalised_to_nfc() {
        assert_eq!(validate_name("cafe\u{301}.txt").unwrap(), "caf\u{e9}.txt");
    }

    #[test]
    fn suffix_keeps_names_within_the_limit_on_char_boundaries() {
        let base = "ü".repeat(125);
        let suffixed = with_suffix(&base, " (restored)");
        assert!(suffixed.len() <= MAX_NAME_BYTES);
        assert!(suffixed.ends_with(" (restored)"));
    }

    #[test]
    fn numbers_go_before_the_ending() {
        for (name, second) in [
            ("report.pdf", "report (1).pdf"),
            ("archive.tar.gz", "archive.tar (1).gz"),
            ("notes", "notes (1)"),
            (".env", ".env (1)"),
        ] {
            assert_eq!(numbered(name, true)[..2], [name, second]);
        }
        assert_eq!(numbered("v1.2", false)[1], "v1.2 (1)");
    }

    #[test]
    fn restored_candidates_start_with_the_original() {
        let candidates = restored_candidates("a.txt");
        assert_eq!(candidates[0], "a.txt");
        assert_eq!(candidates[1], "a.txt (restored)");
        assert_eq!(candidates[2], "a.txt (restored) 2");
    }
}
