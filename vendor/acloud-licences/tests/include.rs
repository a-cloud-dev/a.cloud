use std::path::Path;

use acloud_licences::{List, Package, Problem, Result, Shipped, collect};

const KIT: &str = "[[data]]\nname = \"Words\"\nsource = \"https://example.test/words\"\nlicence = \"MIT\"\nfiles = [\"../words/*.dat\"]\ntext = \"words.txt\"\n";
const OWN: &str = "include = [\"../../../kit/licences/data.toml\"]\n";

fn write(root: &Path, files: &[(&str, &str)]) -> Result<()> {
    for (name, text) in files {
        let path = root.join(name);
        path.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, text))
            .map_err(|error| Problem(format!("{}: {error}", path.display())))?;
    }
    Ok(())
}

fn repository(own: &str, more: &[(&str, &str)]) -> Result<tempfile::TempDir> {
    let folder = tempfile::tempdir().map_err(|error| Problem(error.to_string()))?;
    write(
        folder.path(),
        &[
            ("repo/.git", "gitdir: elsewhere\n"),
            ("repo/plugins/app/licences/list.toml", own),
            ("repo/kit/licences/data.toml", KIT),
            ("repo/kit/licences/words.txt", "Words text"),
            ("repo/kit/words/one.dat", "1"),
            ("repo/kit/words/two.dat", "2"),
        ],
    )?;
    write(folder.path(), more)?;
    Ok(folder)
}

fn read(root: &Path) -> Result<List> {
    List::shared()?.with(&root.join("repo/plugins/app/licences/list.toml"))
}

fn data(list: &List) -> Result<Vec<Package>> {
    collect(
        &Shipped {
            programs: &[],
            page: None,
            page_tools: &[],
            data: &[],
        },
        list,
    )
}

fn refused(own: &str, more: &[(&str, &str)]) -> Result<String> {
    let folder = repository(own, more)?;
    let read = read(folder.path()).and_then(|list| data(&list));
    Ok(read.err().map(|problem| problem.0).unwrap_or_default())
}

#[test]
fn a_named_list_counts_its_paths_from_where_it_stands() -> Result<()> {
    let folder = repository(OWN, &[])?;

    let list = read(folder.path())?;

    let found = data(&list)?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].texts, ["Words text"]);
    assert!(list.declares(&folder.path().join("repo/kit/words/two.dat")));
    Ok(())
}

#[test]
fn a_named_list_that_is_missing_is_an_error() -> Result<()> {
    let problem = refused("include = [\"gone.toml\"]\n", &[])?;

    assert!(problem.contains("gone.toml"), "{problem}");
    assert!(problem.contains("does not exist"), "{problem}");
    Ok(())
}

#[test]
fn a_list_outside_the_repository_is_not_read() -> Result<()> {
    let problem = refused(
        "include = [\"../../../../other.toml\"]\n",
        &[("other.toml", "")],
    )?;

    assert!(problem.contains("outside the repository"), "{problem}");
    Ok(())
}

#[test]
fn a_named_list_names_no_further_list() -> Result<()> {
    let problem = refused(
        "include = [\"more.toml\"]\n",
        &[(
            "repo/plugins/app/licences/more.toml",
            "include = [\"list.toml\"]\n",
        )],
    )?;

    assert!(problem.contains("names lists itself"), "{problem}");
    Ok(())
}

#[test]
fn the_same_entry_twice_is_an_error() -> Result<()> {
    let again = format!("{OWN}{KIT}");
    let problem = refused(
        &again,
        &[
            ("repo/plugins/app/licences/words.txt", "Words text"),
            ("repo/plugins/app/words/one.dat", "1"),
        ],
    )?;

    assert!(problem.contains("Words is listed twice"), "{problem}");
    Ok(())
}

#[test]
fn a_pattern_that_fits_no_file_is_an_error() -> Result<()> {
    let own = "[[data]]\nname = \"None\"\nsource = \"here\"\nlicence = \"CC0-1.0\"\nfiles = [\"*.none\"]\n";

    let problem = refused(own, &[])?;

    assert!(problem.contains("*.none"), "{problem}");
    Ok(())
}
