use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use acloud_base::{Ctx, Error, Tx};
use acloud_search::{
    Among, Answer, Body, Doc, Kind, Mode, Place, Ref, Search, Source, Sources, Target, Trail,
    locate, put,
};
use async_trait::async_trait;
use sqlx::{PgConnection, PgPool};

use crate::kit::*;

const HIDDEN_WORD: &str = "zebrakanarie";
const SHARED_WORD: &str = "gemeinsam";
const UNKNOWN_WORD: &str = "nirgendwort";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    Places,
    Sealed,
    Visible,
    Targets,
}

struct Shelf(Fault);

impl Shelf {
    fn check(&self, asked: Fault) -> Result<(), Error> {
        if self.0 == asked {
            Err(Error::Busy)
        } else {
            Ok(())
        }
    }
}

#[async_trait]
impl Source for Shelf {
    fn kind(&self) -> Kind {
        Kind::Plugin
    }

    async fn places(&self, _: &mut PgConnection, ctx: &Ctx<'_>) -> Result<Vec<i64>, Error> {
        self.check(Fault::Places)?;
        Ok(vec![locate(Place::Home, ctx.require_person()?)])
    }

    async fn visible(
        &self,
        _: &mut PgConnection,
        _: &Ctx<'_>,
        ids: &[i64],
    ) -> Result<HashSet<i64>, Error> {
        self.check(Fault::Visible)?;
        Ok(ids.iter().copied().collect())
    }

    async fn sealed(
        &self,
        _: &mut PgConnection,
        _: &Ctx<'_>,
        _: &[i64],
    ) -> Result<HashSet<i64>, Error> {
        self.check(Fault::Sealed)?;
        Ok(HashSet::new())
    }

    async fn targets(
        &self,
        _: &mut PgConnection,
        _: &[i64],
    ) -> Result<HashMap<i64, Target>, Error> {
        self.check(Fault::Targets)?;
        Ok(HashMap::new())
    }
}

struct Untold;

#[async_trait]
impl Trail for Untold {
    async fn configured(
        &self,
        _: &mut Tx,
        _: i64,
        _: BTreeMap<String, String>,
    ) -> Result<(), Error> {
        Ok(())
    }
}

fn search_with(w: &World, sources: Vec<Arc<dyn Source>>) -> Search {
    Search::new(
        w.cloud.base.clone(),
        Sources::new(sources),
        Arc::new(Untold),
    )
}

fn entry(owner: i64, id: i64, app: &str, words: &str) -> Doc {
    Doc {
        of: Ref {
            kind: Kind::Plugin,
            id,
        },
        title: format!("Notiz {words}"),
        path: format!("/apps/{app}/{id}"),
        author: Some(owner),
        modified_at: acloud_base::secret::unix_now(),
        places: vec![locate(Place::Home, owner)],
        body: Body::Given(format!("{SHARED_WORD} {words}")),
    }
}

async fn store(w: &World, docs: &[Doc]) {
    let mut tx = w.cloud.base.begin();
    put(&mut tx, docs).await.unwrap();
    tx.commit().await.unwrap();
}

async fn answers(w: &World, search: &Search, user: i64, word: &str) -> [Answer; 2] {
    let ctx = Ctx::person(user, &w.cloud.iam);
    let among = Among {
        kinds: &Kind::ALL,
        is_reachable: &|_, path| path.starts_with("/apps/open/"),
    };
    let mut found = Vec::new();
    for mode in [Mode::Instant, Mode::Full] {
        let mut query = asked(word, mode);
        query.limit = 1;
        found.push(search.find(&ctx, &among, &query).await.unwrap());
    }
    found.try_into().unwrap()
}

fn told(answer: &Answer) -> serde_json::Value {
    let mut told = serde_json::to_value(answer).unwrap();
    told["tookMs"] = 0.into();
    told
}

#[sqlx::test]
async fn a_hit_that_was_taken_out_leaves_no_trace(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let search = search_with(&w, vec![Arc::new(Shelf(Fault::None))]);
    store(&w, &[entry(alice, 1, "open", "offen")]).await;
    let before = answers(&w, &search, alice, SHARED_WORD).await;
    let nothing = answers(&w, &search, alice, UNKNOWN_WORD).await;

    let better = format!("{HIDDEN_WORD} {SHARED_WORD} {SHARED_WORD} {SHARED_WORD}");
    store(&w, &[entry(alice, 2, "closed", &better)]).await;

    for (hidden, unknown) in answers(&w, &search, alice, HIDDEN_WORD)
        .await
        .iter()
        .zip(&nothing)
    {
        assert_eq!(told(hidden), told(unknown));
        assert!(hidden.groups.is_empty() && hidden.next_offset.is_none());
    }
    let [_, after] = answers(&w, &search, alice, SHARED_WORD).await;
    assert_eq!(told(&after), told(&before[1]));
    assert_eq!((after.groups[0].total, after.next_offset), (1, None));
    let ctx = Ctx::person(alice, &w.cloud.iam);
    let query = asked(HIDDEN_WORD, Mode::Full);
    let open = search.find(&ctx, &Among::EVERYTHING, &query).await.unwrap();
    assert_eq!(hits(&open).len(), 1);
}

#[sqlx::test]
async fn a_kind_without_a_source_gives_no_hits(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    store(&w, &[entry(alice, 1, "open", "offen")]).await;
    let search = search_with(&w, Vec::new());

    for answer in answers(&w, &search, alice, "offen").await {
        assert!(answer.groups.is_empty() && answer.facets.kinds.is_empty());
    }
}

#[sqlx::test]
async fn a_source_that_fails_gives_no_hits_and_is_named(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    store(&w, &[entry(alice, 1, "open", "offen")]).await;

    for fault in [Fault::Places, Fault::Sealed, Fault::Visible, Fault::Targets] {
        let search = search_with(&w, vec![Arc::new(Shelf(fault))]);
        let [_, answer] = answers(&w, &search, alice, "offen").await;
        assert!(answer.groups.is_empty() && answer.facets.kinds.is_empty());
        assert_eq!(answer.late, [Kind::Plugin]);
    }
}
