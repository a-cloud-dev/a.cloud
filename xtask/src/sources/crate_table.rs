use crate::error::Result;
use crate::repo::Repo;

pub struct Row {
    pub dir: String,
    pub allowed: Vec<String>,
}

pub fn read_table(repo: &Repo) -> Result<Option<Vec<Row>>> {
    let Some(text) = repo.read("AGENTS.md")? else {
        return Ok(None);
    };
    let cells: Vec<Vec<&str>> = text
        .lines()
        .filter(|line| line.trim_start().starts_with('|'))
        .map(|line| {
            line.trim()
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect()
        })
        .filter(|cells: &Vec<&str>| cells.len() >= 3 && cells[0].starts_with('`'))
        .collect();
    let dirs: Vec<String> = cells.iter().map(|c| backticked(c[0]).remove(0)).collect();
    let rows = cells
        .iter()
        .map(|c| Row {
            dir: backticked(c[0]).remove(0),
            allowed: backticked(c[2])
                .iter()
                .filter_map(|name| dirs.iter().find(|d| d.rsplit('/').next() == Some(name)))
                .cloned()
                .collect(),
        })
        .collect();
    Ok(Some(rows))
}

fn backticked(cell: &str) -> Vec<String> {
    cell.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    #[test]
    fn table_rows_map_allowed_names_to_directories() {
        let md = "| Path | Owns | May depend on |\n| --- | --- | --- |\n| `crates/core` | x | nothing of ours |\n| `crates/dav` | x | `core` |\n| `web` | x | generated types from `api` |\n";
        let dir = fixture(&[("AGENTS.md", md)]);
        let rows = read_table(&Repo::new(dir.path())).unwrap().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1].allowed, ["crates/core"]);
        assert!(rows[0].allowed.is_empty());
    }
}
