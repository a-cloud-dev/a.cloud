use semver::Version;

pub const OFFERS: &str = "0.8.3";

pub fn is_beyond(needed: &str) -> bool {
    match (Version::parse(needed), Version::parse(OFFERS)) {
        (Ok(needed), Ok(offered)) => needed > offered,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::{OFFERS, is_beyond};

    #[test]
    fn numbers_are_compared_and_what_is_no_version_never_fits() {
        assert!(!is_beyond(OFFERS));
        assert!(!is_beyond("0.7.12"));
        assert!(is_beyond("0.10.0"));
        assert!(is_beyond("1.0.0"));
        assert!(is_beyond("soon"));
    }
}
