use std::collections::HashSet;
use std::sync::Arc;

use acloud_base::{Ctx, Error};
use acloud_search::{
    Among, Body, Doc, Kind, Mode, Place, Ref, Search, Source, Sources, locate, put,
};
use async_trait::async_trait;
use sqlx::{PgConnection, PgPool};

use crate::kit::*;

const HIDDEN: i64 = 600;
const SHOWN: i64 = 1;
const EXACT: &str = "quartalsbericht";
const MISTYPED: &str = "quartalsberciht";
const IN_THE_TEXT: &str = "zebrakanarie";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Guard {
    Closed,
    Unseen,
    Sealed,
}

struct Guarded(Guard);

#[async_trait]
impl Source for Guarded {
    fn kind(&self) -> Kind {
        Kind::Plugin
    }

    async fn places(&self, _: &mut PgConnection, ctx: &Ctx<'_>) -> Result<Vec<i64>, Error> {
        Ok(vec![locate(Place::Home, ctx.require_person()?)])
    }

    async fn visible(
        &self,
        _: &mut PgConnection,
        _: &Ctx<'_>,
        ids: &[i64],
    ) -> Result<HashSet<i64>, Error> {
        let is_seen = |id: &i64| self.0 != Guard::Unseen || *id == SHOWN;
        Ok(ids.iter().copied().filter(is_seen).collect())
    }

    async fn sealed(
        &self,
        _: &mut PgConnection,
        _: &Ctx<'_>,
        ids: &[i64],
    ) -> Result<HashSet<i64>, Error> {
        let is_sealed = |id: &i64| self.0 == Guard::Sealed && *id != SHOWN;
        Ok(ids.iter().copied().filter(is_sealed).collect())
    }
}

fn doc(owner: i64, id: i64) -> Doc {
    let is_shown = id == SHOWN;
    let (app, title, text) = if is_shown {
        (
            "open",
            "Unser Quartalsbericht",
            format!("ein langer Satz, in dem {IN_THE_TEXT} einmal steht"),
        )
    } else {
        ("closed", "Quartalsbericht", [IN_THE_TEXT; 4].join(" "))
    };
    Doc {
        of: Ref {
            kind: Kind::Plugin,
            id,
        },
        title: title.to_owned(),
        path: format!("/apps/{app}/{id}"),
        author: Some(owner),
        modified_at: id,
        places: vec![locate(Place::Home, owner)],
        body: Body::Given(text),
    }
}

async fn ids_found(w: &World, guard: Guard, user: i64, word: &str, mode: Mode) -> Vec<i64> {
    let search = Search::new(
        w.cloud.base.clone(),
        Sources::new(vec![Arc::new(Guarded(guard))]),
    );
    let closed = [(Kind::Plugin, "/apps/closed/".to_owned())];
    let among = Among {
        kinds: &Kind::ALL,
        closed: if guard == Guard::Closed { &closed } else { &[] },
    };
    let ctx = Ctx::person(user, &w.cloud.iam);
    let answer = search.find(&ctx, &among, &asked(word, mode)).await.unwrap();
    assert!(answer.late.is_empty());
    hits(&answer).iter().map(|hit| hit.id).collect()
}

#[sqlx::test]
async fn hidden_hits_with_a_better_rank_take_no_place(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    let docs: Vec<Doc> = (SHOWN..=SHOWN + HIDDEN).map(|id| doc(alice, id)).collect();
    let mut tx = w.cloud.base.begin();
    put(&mut tx, &docs).await.unwrap();
    tx.commit().await.unwrap();

    for guard in [Guard::Closed, Guard::Unseen] {
        for word in [EXACT, MISTYPED] {
            for mode in [Mode::Instant, Mode::Full] {
                assert_eq!(ids_found(&w, guard, alice, word, mode).await, [SHOWN]);
            }
        }
    }
    for guard in [Guard::Closed, Guard::Unseen, Guard::Sealed] {
        let found = ids_found(&w, guard, alice, IN_THE_TEXT, Mode::Full).await;
        assert_eq!(found, [SHOWN]);
    }
}
