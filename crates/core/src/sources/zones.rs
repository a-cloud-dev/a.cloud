use acloud_base::{Ctx, Result};
use acloud_search::{Among, Answer, Kind, Query};

use crate::Cloud;
use crate::access::{TargetKind, TrustContext, ZoneSnapshot, allowed_search_kinds, decide};

impl Cloud {
    pub async fn find_in_trust(
        &self,
        ctx: &Ctx<'_>,
        query: &Query,
        (snapshot, trust): (&ZoneSnapshot, &TrustContext),
    ) -> Result<Answer> {
        let kinds = allowed_search_kinds(snapshot, trust);
        let closed = closed_apps(snapshot, trust);
        let among = Among {
            kinds: &kinds,
            closed: &closed,
        };
        self.search.find(ctx, &among, query).await
    }
}

fn closed_apps(snapshot: &ZoneSnapshot, trust: &TrustContext) -> Vec<(Kind, String)> {
    let named = snapshot.policies.keys();
    let apps = named.filter(|(of, _)| *of == TargetKind::Plugin);
    apps.filter(|(of, app)| !decide(snapshot, trust, *of, app).is_allowed())
        .map(|(_, app)| (Kind::Plugin, format!("/apps/{app}/")))
        .collect()
}
