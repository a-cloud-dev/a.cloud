use std::collections::{HashMap, VecDeque};

use acloud_base::{Error, Result};
use acloud_core::Cloud;
use acloud_core::files::{Crumb, Entry};

const MAX_VISITED: usize = 50_000;

pub struct Found {
    pub entry: Entry,
    pub crumbs: Vec<Crumb>,
}

pub async fn find(cloud: &Cloud, token: &str, node_id: i64) -> Result<Found> {
    let root = cloud.shares.link_entry(token, &[]).await?;
    let root_crumb = Crumb {
        id: root.node.id,
        name: root.name.clone(),
    };
    if root.node.id == node_id {
        return Ok(Found {
            entry: root,
            crumbs: vec![root_crumb],
        });
    }
    if !root.node.is_dir {
        return Err(Error::NotFound);
    }
    let mut parents: HashMap<i64, (i64, String)> = HashMap::new();
    let mut queue = VecDeque::from([root.node.id]);
    let mut visited = 0_usize;
    while let Some(folder) = queue.pop_front() {
        for child in cloud.shares.link_children(token, folder).await? {
            visited += 1;
            if visited > MAX_VISITED {
                return Err(Error::NotFound);
            }
            parents.insert(child.node.id, (folder, child.name.clone()));
            if child.node.id == node_id {
                let crumbs = trail(&root_crumb, &parents, &child);
                return Ok(Found {
                    entry: child,
                    crumbs,
                });
            }
            if child.node.is_dir {
                queue.push_back(child.node.id);
            }
        }
    }

    Err(Error::NotFound)
}

fn trail(root: &Crumb, parents: &HashMap<i64, (i64, String)>, found: &Entry) -> Vec<Crumb> {
    let mut crumbs = Vec::new();
    let mut current = found.node.id;
    while let Some((parent, name)) = parents.get(&current) {
        crumbs.push(Crumb {
            id: current,
            name: name.clone(),
        });
        if *parent == root.id {
            break;
        }
        current = *parent;
    }
    crumbs.push(root.clone());
    crumbs.reverse();
    crumbs
}
