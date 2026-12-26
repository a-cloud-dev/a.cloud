use acloud_base::{Ctx, Gate, Result};
use acloud_search::{Among, Answer, Kind, Query, Search};

pub async fn results(
    search: &Search,
    gate: &dyn Gate,
    me: i64,
    allowed: &[Kind],
    is_open: impl Fn(&str) -> bool + Sync,
    query: &Query,
) -> Result<Answer> {
    let among = Among {
        kinds: allowed,
        is_reachable: &|kind, path| kind != Kind::Plugin || is_open(path),
    };
    search.find(&Ctx::person(me, gate), &among, query).await
}
