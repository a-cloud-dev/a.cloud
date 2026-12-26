use super::model::{TargetKind, ZoneSnapshot};
use super::{Origin, decide};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveRefusal {
    NoZoneKnown,
    LocksOut,
}

impl SaveRefusal {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NoZoneKnown => "zones_unknown",
            Self::LocksOut => "zones_lock_out",
        }
    }
}

#[must_use]
pub fn refusal_to_save(
    after: &ZoneSnapshot,
    saver: &Origin,
    is_header_heard: bool,
) -> Option<SaveRefusal> {
    if asks_for_a_higher_zone(after) && !recognises_zones(after, saver, is_header_heard) {
        return Some(SaveRefusal::NoZoneKnown);
    }
    decide(after, &saver.trust(after), TargetKind::App, "admin")
        .restriction()
        .map(|_| SaveRefusal::LocksOut)
}

fn asks_for_a_higher_zone(after: &ZoneSnapshot) -> bool {
    let lowest = after.zones.iter().map(|zone| zone.rank).min();
    after.policies.values().any(|policy| {
        let asked = after
            .zones
            .iter()
            .find(|zone| zone.id == policy.min_zone_id);
        asked.map(|zone| zone.rank) != lowest
    })
}

fn recognises_zones(after: &ZoneSnapshot, saver: &Origin, is_header_heard: bool) -> bool {
    saver.fixed_zone.is_some()
        || after.zones.iter().any(|zone| {
            !zone.cidrs.is_empty() || (is_header_heard && !zone.proxy_header_value.is_empty())
        })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::access::{ExposurePolicy, NetworkZone, OutsideUi};

    fn zones(office: &[&str], asked: &[(&str, &str)]) -> ZoneSnapshot {
        let zone = |id: &str, rank, cidrs: &[&str]| NetworkZone {
            id: id.to_owned(),
            label: id.to_owned(),
            rank,
            cidrs: cidrs.iter().map(|cidr| (*cidr).to_owned()).collect(),
            proxy_header_value: id.to_owned(),
        };
        let policies = asked
            .iter()
            .map(|(app, least)| {
                let policy = ExposurePolicy {
                    target_kind: TargetKind::App,
                    target_id: (*app).to_owned(),
                    min_zone_id: (*least).to_owned(),
                    outside_ui: OutsideUi::Lock,
                    mask_metadata: false,
                    allow_cross_zone_write_only: false,
                };
                ((TargetKind::App, (*app).to_owned()), policy)
            })
            .collect::<BTreeMap<_, _>>();
        ZoneSnapshot {
            zones: vec![zone("public", 0, &[]), zone("office", 10, office)],
            policies,
            refused: Vec::new(),
        }
    }

    fn from(address: &str) -> Origin {
        Origin {
            address: address.parse().ok(),
            ..Origin::default()
        }
    }

    #[test]
    fn a_higher_zone_needs_a_way_to_tell_zones_apart() {
        let unknown = zones(&[], &[("files", "office")]);

        let refused = refusal_to_save(&unknown, &from("192.0.2.1"), false);

        assert_eq!(refused, Some(SaveRefusal::NoZoneKnown));
        assert_eq!(refusal_to_save(&unknown, &from("192.0.2.1"), true), None);
        let open = zones(&[], &[("files", "public")]);
        assert_eq!(refusal_to_save(&open, &from("192.0.2.1"), false), None);
    }

    #[test]
    fn nobody_shuts_themselves_out_of_the_administration() {
        let after = zones(&["10.8.0.0/16"], &[("admin", "office")]);

        let outside = refusal_to_save(&after, &from("192.0.2.1"), false);

        assert_eq!(outside, Some(SaveRefusal::LocksOut));
        assert_eq!(refusal_to_save(&after, &from("10.8.0.9"), false), None);
    }
}
