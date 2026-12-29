use std::path::Path;

use acloud_licences::{List, Package, Problem, Program, Result, Shipped, collect, render};

const TARGET: &str = "wasm32-unknown-unknown";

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

fn folder() -> Result<tempfile::TempDir> {
    tempfile::tempdir().map_err(|error| Problem(error.to_string()))
}

fn app(root: &Path) -> Result<()> {
    write(
        root,
        &[
            (
                "app/Cargo.toml",
                "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\nused = { path = \"../used\" }\n[dev-dependencies]\ntested = { path = \"../tested\" }\n[workspace]\n",
            ),
            ("app/src/lib.rs", ""),
            (
                "app/Cargo.lock",
                "version = 4\n\n[[package]]\nname = \"app\"\nversion = \"0.1.0\"\ndependencies = [\"tested\", \"used\"]\n\n[[package]]\nname = \"tested\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"used\"\nversion = \"2.0.0\"\n",
            ),
            (
                "used/Cargo.toml",
                "[package]\nname = \"used\"\nversion = \"2.0.0\"\nlicense = \"MIT\"\nrepository = \"https://example.test/used\"\n",
            ),
            ("used/src/lib.rs", ""),
            (
                "tested/Cargo.toml",
                "[package]\nname = \"tested\"\nversion = \"1.0.0\"\n",
            ),
            ("tested/src/lib.rs", ""),
        ],
    )
}

fn page(root: &Path) -> Result<()> {
    write(
        root,
        &[
            (
                "app/package.json",
                r#"{"dependencies":{"shown":"1"},"devDependencies":{"tool":"1"}}"#,
            ),
            (
                "app/node_modules/shown/package.json",
                r#"{"name":"shown","version":"1.2.3","license":"ISC","dependencies":{"below":"1"}}"#,
            ),
            ("app/node_modules/shown/LICENSE", "Shown text"),
            (
                "app/node_modules/shown/node_modules/below/package.json",
                r#"{"name":"below","version":"4.0.0","license":"MIT"}"#,
            ),
            (
                "app/node_modules/shown/node_modules/below/license.md",
                "Below text",
            ),
            (
                "app/node_modules/tool/package.json",
                r#"{"name":"tool","version":"9.0.0"}"#,
            ),
        ],
    )
}

fn of(root: &Path, list: &List, has_page: bool) -> Result<Vec<Package>> {
    let app = root.join("app");
    let shipped = Shipped {
        programs: &[Program {
            root: &app,
            arguments: &[],
            targets: &[TARGET],
        }],
        page: has_page.then(|| app.clone()),
        page_tools: &[],
        data: &[],
    };
    collect(&shipped, list)
}

#[test]
fn a_shipped_crate_without_a_text_stops_it_and_is_named() -> Result<()> {
    let root = folder()?;
    app(root.path())?;

    let problem = of(root.path(), &List::shared()?, false).err();

    let said = problem.map(|problem| problem.0).unwrap_or_default();
    assert!(said.contains("used 2.0.0"), "{said}");
    assert!(!said.contains("tested"), "{said}");
    Ok(())
}

#[test]
fn what_is_shipped_is_listed_and_the_app_itself_and_its_tools_are_not() -> Result<()> {
    let root = folder()?;
    app(root.path())?;
    page(root.path())?;
    write(
        root.path(),
        &[
            ("used/LICENSE", "Used text"),
            ("used/native/NOTICE", "Inner"),
        ],
    )?;

    let packages = of(root.path(), &List::shared()?, true)?;

    let labels: Vec<_> = packages.iter().map(Package::label).collect();
    assert_eq!(
        labels,
        ["used 2.0.0", "below 4.0.0", "shown 1.2.3"]
            .map(str::to_owned)
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
    );
    let file = render("Texts", &packages);
    for text in ["Used text", "Inner", "Shown text", "Below text"] {
        assert!(file.contains(text), "{text}");
    }
    Ok(())
}

#[test]
fn an_app_brings_its_own_list_for_what_no_lock_file_knows() -> Result<()> {
    let root = folder()?;
    app(root.path())?;
    write(
        root.path(),
        &[
            ("app/licences/used.txt", "From the repository"),
            ("app/licences/words.txt", "Words by others"),
            (
                "app/licences/list.toml",
                "[[package]]\nname = \"used\"\nkind = \"rust\"\ntexts = [\"used.txt\"]\nwhy = \"The package carries none\"\n[[data]]\nname = \"Word list\"\nlicence = \"CC-BY-SA-4.0\"\nsource = \"https://example.test/words\"\nfiles = [\"../src/lib.rs\"]\ntext = \"words.txt\"\n",
            ),
        ],
    )?;
    let list = List::shared()?.with(&root.path().join("app/licences/list.toml"))?;

    let file = render("Texts", &of(root.path(), &list, false)?);

    assert!(file.contains("From the repository"));
    assert!(file.contains("Words by others"));
    assert!(file.contains("Word list (data, CC-BY-SA-4.0)"));
    Ok(())
}

#[test]
fn a_file_built_from_a_lock_file_of_its_own_brings_its_crates() -> Result<()> {
    let root = folder()?;
    app(root.path())?;
    write(
        root.path(),
        &[
            ("app/assets/sealed.wasm", "x"),
            ("app/assets/other.wasm", "x"),
            ("app/assets/given.wasm", "x"),
            (
                "app/licences/list.toml",
                "[[built]]\nfile = \"../assets/sealed.wasm\"\nfrom = \"../sealed\"\n[[data]]\nname = \"Given\"\nlicence = \"CC0-1.0\"\nsource = \"https://example.test\"\nfiles = [\"../assets/given.wasm\"]\n",
            ),
        ],
    )?;

    let list = List::shared()?.with(&root.path().join("app/licences/list.toml"))?;

    let app = root.path().join("app");
    assert!(list.declares(&app.join("assets/sealed.wasm")));
    assert!(list.declares(&app.join("assets/given.wasm")));
    assert!(!list.declares(&app.join("assets/other.wasm")));
    assert_eq!(list.built().len(), 1);
    assert!(list.built()[0].from.ends_with("licences/../sealed"));
    Ok(())
}

#[test]
fn data_of_a_package_that_is_no_longer_shipped_is_named() -> Result<()> {
    let root = folder()?;
    app(root.path())?;
    write(
        root.path(),
        &[
            ("used/LICENSE", "Used text"),
            (
                "app/licences/list.toml",
                "[[data]]\nname = \"Old font\"\npackage = \"gone\"\nlicence = \"OFL-1.1\"\nsource = \"https://example.test\"\ntext = \"OFL.txt\"\n",
            ),
        ],
    )?;
    let list = List::shared()?.with(&root.path().join("app/licences/list.toml"))?;

    let said = of(root.path(), &list, false).err().map(|problem| problem.0);

    assert!(said.unwrap_or_default().contains("Old font"));
    Ok(())
}

#[test]
fn a_file_that_is_named_and_missing_is_told_and_one_that_is_there_is_not() -> Result<()> {
    let root = folder()?;
    app(root.path())?;
    write(
        root.path(),
        &[
            ("app/assets/engine.wasm", "x"),
            ("app/assets/words/one.dat", "x"),
            (
                "kit/data.toml",
                "[[data]]\nname = \"Fonts\"\nlicence = \"CC0-1.0\"\nsource = \"https://example.test\"\nfiles = [\"../app/assets/fonts/*.woff2\"]\n",
            ),
            (
                "app/licences/list.toml",
                "include = [\"../../kit/data.toml\"]\n[[built]]\nfile = \"../assets/engine.wasm\"\nalso = [\"../assets/engine.js\"]\nfrom = \"../engine\"\n[[built]]\nfile = \"../assets/second.wasm\"\nfrom = \"../engine\"\n[[data]]\nname = \"Words\"\nlicence = \"CC0-1.0\"\nsource = \"https://example.test\"\nfiles = [\"../assets/words/*.dat\", \"../assets/words/two.dat\"]\n[[data]]\nname = \"In a crate\"\npackage = \"used\"\nlicence = \"CC0-1.0\"\nsource = \"https://example.test\"\nfiles = [\"fonts/One.ttf\"]\n",
            ),
            (".git/HEAD", ""),
        ],
    )?;
    let list = List::shared()?.with(&root.path().join("app/licences/list.toml"))?;

    let missing = list.missing();

    let mut names: Vec<_> = missing
        .iter()
        .filter_map(|path| path.file_name()?.to_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["*.woff2", "engine.js", "second.wasm", "two.dat"]);
    assert!(
        missing
            .iter()
            .all(|path| !path.to_string_lossy().contains(".."))
    );
    assert!(!list.declares(&root.path().join("app/assets/engine.js")));
    write(root.path(), &[("app/assets/engine.js", "x")])?;
    assert!(list.declares(&root.path().join("app/assets/engine.js")));
    Ok(())
}
