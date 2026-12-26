use super::rules::{LIST, Rules};
use crate::error::Result;
use crate::git;
use crate::repo::Repo;

pub struct Base {
    pub name: String,
    pub rules: Rules,
    pub files: Vec<String>,
    pub moved: Vec<(String, String)>,
}

pub fn bases(repo: &Repo) -> Result<Option<Vec<Base>>> {
    let Some(revisions) = git::earlier(repo) else {
        return Ok(None);
    };
    let mut bases = Vec::new();
    for revision in revisions {
        if let Some(text) = git::text_at(repo, &revision, LIST) {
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
    let arguments = ["ls-tree", "-r", "-z", "--name-only", revision];
    git::names(repo.root(), &arguments).unwrap_or_default()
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
    let listed = git::names(repo.root(), &arguments).unwrap_or_default();
    listed
        .as_chunks::<3>()
        .0
        .iter()
        .map(|[_, from, to]| (from.clone(), to.clone()))
        .collect()
}
