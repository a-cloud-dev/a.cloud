use super::rules::{LIST, Rules};
use crate::checks::history::{self, git};
use crate::error::Result;
use crate::repo::Repo;

pub struct Base {
    pub name: String,
    pub rules: Rules,
    pub files: Vec<String>,
    pub moved: Vec<(String, String)>,
}

pub fn bases(repo: &Repo) -> Result<Option<Vec<Base>>> {
    let Some(revisions) = history::earlier(repo) else {
        return Ok(None);
    };
    let mut bases = Vec::new();
    for revision in revisions {
        if let Some(text) = history::text_at(repo, &revision, LIST) {
            bases.push(Base {
                name: revision.chars().take(8).collect(),
                rules: Rules::parse(&text)?,
                files: files(repo, &revision),
                moved: moved(repo, &revision),
            });
        }
    }
    Ok(Some(bases))
}

fn files(repo: &Repo, revision: &str) -> Vec<String> {
    let listed = git(repo, &["ls-tree", "-r", "-z", "--name-only", revision]);
    let listed = listed.unwrap_or_default();
    let names = listed.split('\0').filter(|name| !name.is_empty());
    names.map(str::to_owned).collect()
}

fn moved(repo: &Repo, revision: &str) -> Vec<(String, String)> {
    let arguments = [
        "diff",
        "-M",
        "--diff-filter=R",
        "--name-status",
        "-z",
        revision,
    ];
    let listed = git(repo, &arguments).unwrap_or_default();
    let parts: Vec<&str> = listed.split('\0').collect();
    parts
        .as_chunks::<3>()
        .0
        .iter()
        .map(|[_, from, to]| ((*from).to_owned(), (*to).to_owned()))
        .collect()
}
