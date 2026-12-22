use std::net::IpAddr;

use ipnet::IpNet;

use crate::search::Kind;

use super::model::{
    AccessDecision, ExposurePolicy, NetworkZone, OutsideUi, TargetKind, TrustContext, ZoneSnapshot,
};

pub fn parse_cidr(entry: &str) -> Option<IpNet> {
    let trimmed = entry.trim();
    trimmed
        .parse::<IpNet>()
        .ok()
        .or_else(|| trimmed.parse::<IpAddr>().ok().map(IpNet::from))
}

pub fn resolve_trust(
    snapshot: &ZoneSnapshot,
    fixed_zone: Option<&str>,
    proxy_header: Option<&str>,
    client_ip: Option<IpAddr>,
) -> TrustContext {
    if let Some(pinned) = fixed_zone.map(str::trim).filter(|value| !value.is_empty()) {
        if let Some(found) = snapshot.zones.iter().find(|zone| zone.id == pinned) {
            return TrustContext {
                zone_id: found.id.clone(),
                zone_label: found.label.clone(),
                rank: found.rank,
                bound_by_container: true,
            };
        }
        return TrustContext {
            zone_id: pinned.to_owned(),
            zone_label: pinned.to_owned(),
            rank: 0,
            bound_by_container: true,
        };
    }
    if let Some(header) = proxy_header
        .map(str::trim)
        .filter(|value| !value.is_empty())
        && let Some(found) = snapshot.zones.iter().find(|zone| {
            !zone.proxy_header_value.is_empty()
                && zone.proxy_header_value.eq_ignore_ascii_case(header)
        })
    {
        return trust_of(found, false);
    }
    if let Some(ip) = client_ip
        && let Some(found) = highest_cidr_match(&snapshot.zones, ip)
    {
        return trust_of(found, false);
    }
    let has_cidr_rules = snapshot
        .zones
        .iter()
        .any(|zone| zone.rank > 0 && !zone.cidrs.is_empty());
    let fallback = if has_cidr_rules {
        snapshot.zones.iter().min_by_key(|zone| zone.rank)
    } else {
        snapshot.zones.iter().max_by_key(|zone| zone.rank)
    };
    fallback.map_or_else(
        || TrustContext {
            zone_id: "public".to_owned(),
            zone_label: "Public".to_owned(),
            rank: 0,
            bound_by_container: false,
        },
        |zone| trust_of(zone, false),
    )
}

fn trust_of(zone: &NetworkZone, bound_by_container: bool) -> TrustContext {
    TrustContext {
        zone_id: zone.id.clone(),
        zone_label: zone.label.clone(),
        rank: zone.rank,
        bound_by_container,
    }
}

fn highest_cidr_match(zones: &[NetworkZone], ip: IpAddr) -> Option<&NetworkZone> {
    zones
        .iter()
        .filter(|zone| {
            zone.cidrs
                .iter()
                .filter_map(|cidr| parse_cidr(cidr))
                .any(|net| net.contains(&ip))
        })
        .max_by_key(|zone| zone.rank)
}

pub fn decide(
    snapshot: &ZoneSnapshot,
    trust: &TrustContext,
    target_kind: TargetKind,
    target_id: &str,
) -> AccessDecision {
    let policy = find_policy(snapshot, target_kind, target_id);
    let Some(policy) = policy else {
        return AccessDecision::Allowed;
    };
    let (required_rank, zone_label) = snapshot
        .zones
        .iter()
        .find(|zone| zone.id == policy.min_zone_id)
        .map_or((i32::MAX, policy.min_zone_id.clone()), |zone| {
            (zone.rank, zone.label.clone())
        });
    if trust.rank >= required_rank {
        return AccessDecision::Allowed;
    }
    match policy.outside_ui {
        OutsideUi::Hide => AccessDecision::Hidden {
            required_zone: policy.min_zone_id.clone(),
            zone_label,
            mask_metadata: policy.mask_metadata,
        },
        OutsideUi::Lock => AccessDecision::Locked {
            required_zone: policy.min_zone_id.clone(),
            zone_label,
            mask_metadata: policy.mask_metadata,
        },
    }
}

fn find_policy<'a>(
    snapshot: &'a ZoneSnapshot,
    target_kind: TargetKind,
    target_id: &str,
) -> Option<&'a ExposurePolicy> {
    if let Some(found) = snapshot.policies.get(&(target_kind, target_id.to_owned())) {
        return Some(found);
    }
    if target_kind == TargetKind::App && target_id == "office" {
        return snapshot
            .policies
            .get(&(TargetKind::App, "files".to_owned()));
    }
    None
}

pub const fn app_for_search_kind(kind: Kind) -> &'static str {
    match kind {
        Kind::File => "files",
        Kind::Wiki => "wiki",
        Kind::Issue => "projects",
        Kind::Mail => "mail",
        Kind::Chat => "chat",
        Kind::Event => "calendar",
        Kind::Contact | Kind::Person => "contacts",
        Kind::Plugin => "plugins",
    }
}

pub fn allowed_search_kinds(snapshot: &ZoneSnapshot, trust: &TrustContext) -> Vec<Kind> {
    Kind::ALL
        .into_iter()
        .filter(|kind| {
            *kind == Kind::Plugin
                || decide(snapshot, trust, TargetKind::App, app_for_search_kind(*kind)).is_allowed()
        })
        .collect()
}

pub fn plugin_id_from_path(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/apps/")?;
    let id = rest.split('/').next()?;
    (!id.is_empty()).then_some(id)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn sample_snapshot() -> ZoneSnapshot {
        let mut policies = BTreeMap::new();
        policies.insert(
            (TargetKind::App, "files".to_owned()),
            ExposurePolicy {
                target_kind: TargetKind::App,
                target_id: "files".to_owned(),
                min_zone_id: "vpn".to_owned(),
                outside_ui: OutsideUi::Lock,
                mask_metadata: true,
                allow_cross_zone_write_only: false,
            },
        );
        ZoneSnapshot {
            zones: vec![
                NetworkZone {
                    id: "public".to_owned(),
                    label: "Public".to_owned(),
                    rank: 0,
                    cidrs: vec![],
                    proxy_header_value: "public".to_owned(),
                },
                NetworkZone {
                    id: "vpn".to_owned(),
                    label: "Corporate VPN".to_owned(),
                    rank: 10,
                    cidrs: vec!["10.8.0.0/16".to_owned()],
                    proxy_header_value: "vpn".to_owned(),
                },
            ],
            policies,
        }
    }

    #[test]
    fn container_zone_cannot_be_elevated_by_headers_or_ip() {
        let snapshot = sample_snapshot();
        let ip: IpAddr = "10.8.0.42".parse().unwrap_or(IpAddr::from([127, 0, 0, 1]));
        let trust = resolve_trust(&snapshot, Some("public"), Some("vpn"), Some(ip));
        assert_eq!(trust.zone_id, "public");
        assert!(trust.bound_by_container);
        assert!(!decide(&snapshot, &trust, TargetKind::App, "files").is_allowed());
        assert!(!decide(&snapshot, &trust, TargetKind::App, "office").is_allowed());
        assert!(decide(&snapshot, &trust, TargetKind::App, "chat").is_allowed());
        assert!(!allowed_search_kinds(&snapshot, &trust).contains(&Kind::File));
    }

    #[test]
    fn cidr_matching_grants_vpn_and_blocks_public_ip() {
        let snapshot = sample_snapshot();
        let vpn_ip: IpAddr = "10.8.4.9".parse().unwrap_or(IpAddr::from([127, 0, 0, 1]));
        let pub_ip: IpAddr = "203.0.113.5"
            .parse()
            .unwrap_or(IpAddr::from([127, 0, 0, 1]));
        let vpn_trust = resolve_trust(&snapshot, None, None, Some(vpn_ip));
        let pub_trust = resolve_trust(&snapshot, None, None, Some(pub_ip));
        assert_eq!(vpn_trust.zone_id, "vpn");
        assert!(decide(&snapshot, &vpn_trust, TargetKind::App, "files").is_allowed());
        assert_eq!(pub_trust.zone_id, "public");
        assert!(!decide(&snapshot, &pub_trust, TargetKind::App, "files").is_allowed());
    }
}
