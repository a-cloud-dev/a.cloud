use acloud_base::{Ctx, Gate, Result};
use acloud_search::{Among, Answer, Kind, Query, Search};

pub async fn results(
    search: &Search,
    gate: &dyn Gate,
    me: i64,
    allowed: &[Kind],
    closed: &[(Kind, String)],
    query: &Query,
) -> Result<Answer> {
    let among = Among {
        kinds: allowed,
        closed,
    };
    search.find(&Ctx::person(me, gate), &among, query).await
}
