use acloud_base::{Ctx, Result};
use acloud_search::{Among, Answer, Kind, Query};

use crate::Cloud;
use acloud_rights::zones::{TargetKind, TrustContext, ZoneSnapshot, decide};

impl Cloud {
    pub async fn find_in_trust(
        &self,
        ctx: &Ctx<'_>,
        query: &Query,
        (snapshot, trust): (&ZoneSnapshot, &TrustContext),
    ) -> Result<Answer> {
        let kinds = open_kinds(snapshot, trust);
        let closed = closed_apps(snapshot, trust);
        let among = Among {
            kinds: &kinds,
            closed: &closed,
        };
        self.search.find(ctx, &among, query).await
    }
}

fn open_kinds(snapshot: &ZoneSnapshot, trust: &TrustContext) -> Vec<Kind> {
    let is_open = |app| decide(snapshot, trust, TargetKind::App, app).is_allowed();
    Kind::ALL
        .into_iter()
        .filter(|kind| match kind {
            Kind::File => is_open("files"),
            Kind::Person => is_open("people"),
            Kind::Plugin => true,
        })
        .collect()
}

fn closed_apps(snapshot: &ZoneSnapshot, trust: &TrustContext) -> Vec<(Kind, String)> {
    let named = snapshot.policies.keys();
    named
        .filter(|(of, app)| !decide(snapshot, trust, *of, app).is_allowed())
        .map(|(_, app)| (Kind::Plugin, format!("/apps/{app}/")))
        .collect()
}

#[cfg(test)]
mod tests {
    use acloud_rights::zones::{ExposurePolicy, NetworkZone, OutsideUi, trust_in_zone};

    use super::*;

    #[test]
    fn a_kind_whose_app_is_closed_in_the_zone_is_not_searched() {
        let zone = |id: &str, rank| NetworkZone {
            id: id.to_owned(),
            label: id.to_owned(),
            rank,
            cidrs: Vec::new(),
            proxy_header_value: String::new(),
        };
        let policy = ExposurePolicy {
            target_kind: TargetKind::App,
            target_id: "files".to_owned(),
            min_zone_id: "vpn".to_owned(),
            outside_ui: OutsideUi::Lock,
            mask_metadata: true,
            allow_cross_zone_write_only: false,
        };
        let snapshot = ZoneSnapshot {
            zones: vec![zone("public", 0), zone("vpn", 10)],
            policies: [((TargetKind::App, "files".to_owned()), policy)].into(),
            refused: Vec::new(),
        };
        let kinds = |zone| open_kinds(&snapshot, &trust_in_zone(&snapshot, zone));

        assert_eq!(kinds("public"), [Kind::Person, Kind::Plugin]);
        assert!(kinds("vpn").contains(&Kind::File));
    }
}
