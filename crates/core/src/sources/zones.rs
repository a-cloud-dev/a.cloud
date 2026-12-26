use acloud_base::{Ctx, Result};
use acloud_search::{Among, Answer, Kind, Query};

use crate::Cloud;
use crate::access::{
    TargetKind, TrustContext, ZoneSnapshot, allowed_search_kinds, decide, plugin_id_from_path,
};

impl Cloud {
    pub async fn find_in_trust(
        &self,
        user: i64,
        query: &Query,
        (snapshot, trust): (&ZoneSnapshot, &TrustContext),
    ) -> Result<Answer> {
        let kinds = allowed_search_kinds(snapshot, trust);
        let is_open = |path: &str| {
            let app = plugin_id_from_path(path);
            app.is_some_and(|app| decide(snapshot, trust, TargetKind::Plugin, app).is_allowed())
        };
        let among = Among {
            kinds: &kinds,
            is_reachable: &|kind, path| kind != Kind::Plugin || is_open(path),
        };
        let ctx = Ctx::person(user, &self.iam);
        self.search.find(&ctx, &among, query).await
    }
}
