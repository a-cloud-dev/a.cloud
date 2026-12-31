use super::run;
use crate::repo::Repo;
use crate::testkit::{commit, fixture, found, git};

const INDEX: &str = "# Documents\n\n- [Install](install.md)\n";

fn problems(files: &[(&str, &str)]) -> Vec<String> {
    let found = found(run, files).violations;
    found
        .iter()
        .map(|one| format!("{}:{} {}", one.file, one.line, one.problem))
        .collect()
}

fn with_page(text: &str) -> Vec<String> {
    problems(&[("docs/README.md", INDEX), ("docs/install.md", text)])
}

#[test]
fn links_to_files_folders_and_headings_that_are_there_are_right() {
    let page = "# Install\n\n## The `APP` key, 2nd\n\n[a](#the-app-key-2nd) [b](README.md#documents) \
        [c](../docs) [d](https://example.org/x)\n\n```sh\n[e](gone.md)\n```\n`[f](gone.md)`\n";

    assert!(with_page(page).is_empty());
}

#[test]
fn a_link_that_leads_nowhere_names_its_line() {
    let page = "# Install\n\n[a](gone.md)\n[b](README.md#gone)\n<img src=\"gone.webp\">\n";

    let wanted = [
        "docs/install.md:3 the link to `gone.md` leads nowhere",
        "docs/install.md:4 docs/README.md has no heading for `#gone`",
        "docs/install.md:5 the link to `gone.webp` leads nowhere",
    ];
    assert_eq!(with_page(page), wanted);
}

#[test]
fn a_heading_that_stands_twice_has_two_anchors() {
    let page = "# A\n## Same\n## Same\n[a](#same) [b](#same-1) [c](#same-2)\n";

    let wanted = ["docs/install.md:4 docs/install.md has no heading for `#same-2`"];
    assert_eq!(with_page(page), wanted);
}

#[test]
fn a_path_of_this_repository_has_to_exist_and_other_words_with_a_slash_do_not() {
    let page = "`docs/install.md` `text/plain` `docs/{name}.md` `docs/gone.md`\n";

    let wanted = ["docs/install.md:1 `docs/gone.md` does not exist"];
    assert_eq!(with_page(page), wanted);
}

#[test]
fn a_path_git_ignores_is_made_later_and_need_not_be_there() {
    let page = "`docs/made.env` `docs/gone.env`\n";
    let files = [
        (".gitignore", "docs/made.env\n"),
        ("docs/README.md", INDEX),
        ("docs/install.md", page),
    ];
    let dir = fixture(&files);
    git(dir.path(), &["init", "-q"]);
    commit(dir.path());

    let found = run(&Repo::new(dir.path())).unwrap().violations;

    let problems: Vec<&str> = found.iter().map(|one| one.problem.as_str()).collect();
    assert_eq!(problems, ["`docs/gone.env` does not exist"]);
}

#[test]
fn a_page_is_reached_through_other_pages_or_its_folder() {
    let files = [
        ("docs/README.md", "[a](a.md) [b](b)"),
        ("docs/a.md", "[c](c.md)"),
        ("docs/b/one.md", "text"),
        ("docs/c.md", "text"),
        ("docs/lost.md", "text"),
    ];

    let wanted = ["docs/lost.md:1 no way leads from docs/README.md to this page"];
    assert_eq!(problems(&files), wanted);
}

#[test]
fn a_command_that_is_gone_is_found_also_in_an_example() {
    let page = "Run `cargo xtask verify`.\n\n```sh\ncargo xtask verfiy --only size\n```\n";

    let wanted = ["docs/install.md:4 there is no command `cargo xtask verfiy`"];
    assert_eq!(with_page(page), wanted);
}

#[test]
fn a_setting_is_read_by_the_code_and_the_other_way_round_documented() {
    let config = "struct A {\n    #[env(\"ACLOUD_ROLES\")]\n    a: B,\n    #[env(\"SWEEP\", default = 1)]\n    c: u8,\n}\n";
    let files = [
        ("docs/README.md", INDEX),
        (
            "docs/install.md",
            "`ACLOUD_ROLES`\n`ACLOUD_GONE` `SWEEPER`\n",
        ),
        ("server/src/config.rs", config),
    ];

    let wanted = [
        "docs/install.md:2 nothing reads the setting `ACLOUD_GONE`",
        "server/src/config.rs:4 no document says what the setting `SWEEP` does",
    ];
    assert_eq!(problems(&files), wanted);
}

#[test]
fn a_version_stands_only_where_the_release_raises_it_or_after_since() {
    let page = "x-release-please-start-version\ngit clone --branch v1.2.3 x\nx-release-please-end\n\
        It is there since a.cloud 1.2.0.\nPostgreSQL 17.1.0\na.cloud 1.2.3 can do it\nACLOUD_VERSION=1.2.3\n";

    let wanted = [
        "docs/install.md:6 this names a.cloud 1.2.3 and will be old soon",
        "docs/install.md:7 this names a.cloud 1.2.3 and will be old soon",
        "docs/install.md:7 nothing reads the setting `ACLOUD_VERSION`",
    ];
    let mut found = with_page(page);
    found.sort_by_key(|line| (line.contains("reads"), line.clone()));
    assert_eq!(found, wanted);
}

#[test]
fn notes_of_a_release_keep_what_they_say_but_their_links_have_to_work() {
    let files = [
        ("docs/README.md", "[a](releases)"),
        (
            "docs/releases/1.0.md",
            "a.cloud 1.0.0 `docs/gone.md`\n[b](gone.md)",
        ),
    ];

    let wanted = ["docs/releases/1.0.md:2 the link to `gone.md` leads nowhere"];
    assert_eq!(problems(&files), wanted);
}
