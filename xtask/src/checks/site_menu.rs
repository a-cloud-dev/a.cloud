use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;

const MENU: &str = "site/menu.toml";
const DOCS: &str = "docs";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let Some(menu) = repo.read(MENU)? else {
        return Ok(findings);
    };
    for file in repo.list(DOCS, &["md"])? {
        findings.scanned += 1;
        if !is_named(&menu, &file) {
            findings.add(
                &file,
                1,
                "the website does not know this text and cannot be built",
                "give it a page in site/menu.toml, or a reason under [left_out]",
            );
        }
    }
    Ok(findings)
}

fn is_named(menu: &str, file: &str) -> bool {
    let folders = file.match_indices('/').map(|(end, _)| &file[..=end]);
    std::iter::once(file)
        .chain(folders)
        .any(|name| menu.contains(&format!("\"core:{name}\"")))
}

#[cfg(test)]
mod tests {
    use super::run;
    use crate::testkit::found;

    const MENU: &str = "[left_out]\n\"core:docs/old/\" = \"old\"\n[[part.group]]\npage = [{ path = \"a\", from = \"core:docs/a.md\" }]";

    #[test]
    fn a_text_in_the_menu_or_left_out_is_fine() {
        let files = [
            ("site/menu.toml", MENU),
            ("docs/a.md", "# A"),
            ("docs/old/b.md", "# B"),
        ];
        assert!(found(run, &files).violations.is_empty());
    }

    #[test]
    fn a_text_the_menu_does_not_name_is_found() {
        let files = [("site/menu.toml", MENU), ("docs/c.md", "# C")];
        assert_eq!(found(run, &files).violations.len(), 1);
    }
}
