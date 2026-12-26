use std::path::PathBuf;

use acloud_licences::{List, Program, Result, Shipped, collect, render, unfit};

const LINUX: [&str; 2] = ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"];

#[test]
#[ignore = "needs a checkout of a.cloud in ACLOUD_SOURCE with its packages installed"]
fn the_server_is_covered_completely() -> Result<()> {
    let root = PathBuf::from(std::env::var("ACLOUD_SOURCE").unwrap_or_default());
    let shipped = Shipped {
        programs: &[Program {
            root: &root,
            arguments: &["-p", "acloud"],
            targets: &LINUX,
        }],
        page: Some(root.join("server")),
        page_tools: &["tailwindcss", "vite", "vite>rolldown"],
        data: &["Rust standard library"],
    };

    let packages = collect(&shipped, &List::shared()?)?;

    assert!(packages.len() > 500);
    let unfit: Vec<_> = packages
        .iter()
        .filter(|one| unfit(&one.licence))
        .map(|one| (one.label(), &one.licence))
        .collect();
    assert!(unfit.is_empty(), "{unfit:?}");
    std::fs::write(
        std::env::temp_dir().join("acloud-licences-test.txt"),
        render("T", &packages),
    )
    .ok();
    Ok(())
}

fn files(folder: &std::path::Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            files(&path, found)?;
        } else {
            found.push(path);
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a checkout of a.cloud in ACLOUD_SOURCE"]
fn the_copy_in_a_cloud_is_the_same() -> std::io::Result<()> {
    let own = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let copy = PathBuf::from(std::env::var("ACLOUD_SOURCE").unwrap_or_default())
        .join("vendor/acloud-licences");
    let mut found = Vec::new();
    for part in ["src", "data"] {
        files(&own.join(part), &mut found)?;
    }
    for path in found {
        let inside = path.strip_prefix(&own).unwrap_or(&path);
        assert_eq!(
            std::fs::read(&path)?,
            std::fs::read(copy.join(inside))?,
            "{}",
            inside.display()
        );
    }
    Ok(())
}
