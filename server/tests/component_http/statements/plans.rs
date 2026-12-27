use std::collections::BTreeMap;
use std::io::Write;
use std::time::{Duration, Instant};

use acloud_core::Cloud;
use acloud_core::testing::groups::{create, set_members};
use acloud_core::testing::plans::{
    Plans, Work, fill_folder, left_to_index, plan_everywhere, work_so_far,
};
use acloud_core::testing::plugin_fill::analyze;
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, Terms};

use super::{Counted, LONGER_THAN_EVERY_CACHE, PLUGIN};

const FEW_ENTRIES: i32 = 3;
const MANY_ENTRIES: i32 = 1200;
const MANY_SHARES: usize = 12;
const PATIENCE: Duration = Duration::from_secs(120);
const BETWEEN_LOOKS: Duration = Duration::from_millis(100);
const SHOWN_TABLES: usize = 4;
const CLEARLY_MORE: i64 = 3;
const TOO_FEW_BLOCKS_TO_MATTER: i64 = 1000;
const TOO_FEW_CALLS_TO_MATTER: i64 = 50;

struct Visited {
    path: String,
    work: Work,
}

fn since(earlier: &BTreeMap<String, i64>, now: &BTreeMap<String, i64>) -> BTreeMap<String, i64> {
    now.iter()
        .map(|(name, count)| {
            let before = earlier.get(name).copied().unwrap_or_default();
            (name.clone(), count - before)
        })
        .filter(|(_, count)| *count > 0)
        .collect()
}

fn total(counts: &BTreeMap<String, i64>) -> i64 {
    counts.values().sum()
}

fn is_clearly_more(one: i64, other: i64, too_few: i64) -> bool {
    one.max(other) > one.min(other) * CLEARLY_MORE + too_few
}

impl Visited {
    fn is_apart_from(&self, other: &Self) -> bool {
        let (one, two) = (&self.work, &other.work);
        is_clearly_more(
            total(&one.blocks),
            total(&two.blocks),
            TOO_FEW_BLOCKS_TO_MATTER,
        ) || is_clearly_more(
            total(&one.calls),
            total(&two.calls),
            TOO_FEW_CALLS_TO_MATTER,
        )
    }

    fn or_quieter(self, other: Self) -> Self {
        if total(&other.work.blocks) < total(&self.work.blocks) {
            other
        } else {
            self
        }
    }

    fn told(&self) -> String {
        let mut tables: Vec<_> = self.work.blocks.iter().collect();
        tables.sort_by_key(|(_, blocks)| std::cmp::Reverse(**blocks));
        tables.truncate(SHOWN_TABLES);
        format!(
            "{} blocks {tables:?} and {} calls {:?}",
            total(&self.work.blocks),
            total(&self.work.calls),
            self.work.calls
        )
    }
}

struct Asked {
    path: String,
    is_call: bool,
    is_admin: bool,
}

fn asked(path: &str) -> Asked {
    Asked {
        path: path.to_owned(),
        is_call: path.contains("?call"),
        is_admin: false,
    }
}

impl Counted {
    async fn filled_folder(&self, cloud: &Cloud, owner: i64, entries: i32) -> i64 {
        let folder = self.folder(cloud, owner, &format!("with {entries}")).await;
        let filled = fill_folder(&cloud.owner, folder, entries).await;
        filled.expect("entries");
        folder
    }

    async fn folder(&self, cloud: &Cloud, owner: i64, name: &str) -> i64 {
        let root = cloud.files().root(owner).await.expect("root").node.id;
        let made = cloud.files().create_dir(owner, root, name).await;
        made.expect("a folder").node.id
    }

    async fn share(&self, cloud: &Cloud, owner: i64, node: i64, to: Grantee) {
        let terms = Terms {
            permissions: Permissions::READ,
            expires_at: None,
            password: None,
        };
        let made = cloud.shares().create(owner, node, to, terms).await;
        made.expect("a share");
    }

    async fn folders_with(&self, cloud: &Cloud, readers: i64, entries: i32) -> [Asked; 3] {
        let (admin, member) = (self.world.admin.user.id, self.world.member.user.id);
        let own = self.filled_folder(cloud, member, entries).await;
        let given = self.filled_folder(cloud, admin, entries).await;
        self.share(cloud, admin, given, Grantee::Group(readers))
            .await;
        let given = format!("/files/folders/{given}");
        [
            asked(&format!("/files/folders/{own}")),
            asked(&given),
            Asked {
                is_admin: true,
                ..asked(&given)
            },
        ]
    }

    async fn small_and_large_folders(&self) -> [[Asked; 3]; 2] {
        let cloud = self.world.app.resolve::<Cloud>().await;
        let (admin, member) = (self.world.admin.user.id, self.world.member.user.id);
        let readers = create(&cloud, "readers").await.expect("a group").id;
        let set = set_members(&cloud, readers, &[member]).await;
        set.expect("members");
        for number in 0..MANY_SHARES {
            let name = format!("shared {number}");
            let node = self.folder(&cloud, member, &name).await;
            self.share(&cloud, member, node, Grantee::Person(admin))
                .await;
        }
        let small = self.folders_with(&cloud, readers, FEW_ENTRIES).await;
        let large = self.folders_with(&cloud, readers, MANY_ENTRIES).await;
        [small, large]
    }

    async fn settle(&self) {
        let cloud = self.world.app.resolve::<Cloud>().await;
        let started = Instant::now();
        while left_to_index(&cloud.owner).await.expect("the outbox") > 0 {
            assert!(started.elapsed() < PATIENCE, "the index is never done");
            cloud.search.index_now().await.expect("the index");
            tokio::time::sleep(BETWEEN_LOOKS).await;
        }
        analyze(&cloud.owner).await.expect("statistics");
    }

    async fn visited(&self, pages: &[Asked], plans: Plans) -> Vec<Visited> {
        let url = &self.world.database.url;
        plan_everywhere(url, plans).await.expect("the plans");
        for page in pages {
            self.open(page).await;
        }
        let first = self.one_round(pages).await;
        let second = self.one_round(pages).await;
        let rounds = first.into_iter().zip(second);
        rounds.map(|(one, two)| one.or_quieter(two)).collect()
    }

    async fn one_round(&self, pages: &[Asked]) -> Vec<Visited> {
        tokio::time::sleep(LONGER_THAN_EVERY_CACHE).await;
        let mut found = Vec::new();
        for page in pages {
            found.push(self.visit(page).await);
        }
        found
    }

    async fn visit(&self, page: &Asked) -> Visited {
        let url = &self.world.database.url;
        self.proxy.quiet().await;
        let before = work_so_far(url).await.expect("the work");
        self.open(page).await;
        self.proxy.quiet().await;
        let after = work_so_far(url).await.expect("the work");
        Visited {
            path: page.path.clone(),
            work: Work {
                blocks: since(&before.blocks, &after.blocks),
                calls: since(&before.calls, &after.calls),
            },
        }
    }

    async fn open(&self, page: &Asked) {
        let headers: &[_] = if page.is_call {
            &[("x-plugin-call", "1")]
        } else {
            &[("accept", "application/json, text/html")]
        };
        let account = if page.is_admin {
            &self.world.admin
        } else {
            &self.world.member
        };
        self.get(account, &page.path, headers).await;
    }
}

fn apart(one: &[Visited], other: &[Visited], names: [&str; 2]) -> Vec<String> {
    let mut found = Vec::new();
    for (one, other) in one.iter().zip(other) {
        let [first, second] = names;
        let shown = format!(
            "{first} {}: {}\n{second} {}: {}",
            one.path,
            one.told(),
            other.path,
            other.told()
        );
        writeln!(std::io::stdout(), "{shown}").expect("the table");
        if one.is_apart_from(other) {
            found.push(shown);
        }
    }
    found
}

#[tokio::test(flavor = "multi_thread")]
async fn no_page_does_clearly_more_with_a_kept_plan_or_in_a_large_folder() {
    let counted = Counted::with_the_app().await;
    let [small, large] = counted.small_and_large_folders().await;
    counted.seed().await;
    counted.settle().await;
    let app = format!("/apps/{PLUGIN}");
    let find = format!("{app}/find/needle?call");
    let mut pages = vec![
        asked(&app),
        asked(&find),
        asked("/files"),
        asked("/search/full?q=needle&longer=true"),
        asked("/search/instant?q=needle&longer=true"),
    ];
    pages.extend(large);

    let custom = counted.visited(&pages, Plans::Custom).await;
    let custom_small = counted.visited(&small, Plans::Custom).await;
    let generic = counted.visited(&pages, Plans::Generic).await;
    let generic_small = counted.visited(&small, Plans::Generic).await;

    let first_large = pages.len() - small.len();
    let mut found = apart(&custom, &generic, ["own plan", "kept plan"]);
    for (small, all) in [(&custom_small, &custom), (&generic_small, &generic)] {
        found.extend(apart(small, &all[first_large..], ["small", "large"]));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
