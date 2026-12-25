pub fn is_own_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains(|one: char| one == '\\' || one.is_control())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_browser_reads_as_another_server_is_refused() {
        for path in ["/", "/files/folders/3", "/apps/notes?page=2#end"] {
            assert!(is_own_path(path), "{path:?}");
        }
        for path in [
            "",
            "files",
            "https://evil.example",
            "//evil.example",
            "/\\evil.example",
            "/\t/evil.example",
            "/\n/evil.example",
        ] {
            assert!(!is_own_path(path), "{path:?}");
        }
    }
}
