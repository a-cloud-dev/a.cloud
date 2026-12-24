use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => public_v6(ip),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Internet,
    OwnNetwork,
    Never,
    Unresolved,
}

pub fn reach_of(addresses: &[IpAddr]) -> Reach {
    if addresses.is_empty() {
        Reach::Unresolved
    } else if addresses.iter().all(|ip| is_public(*ip)) {
        Reach::Internet
    } else if addresses.iter().any(|ip| is_reachable_inside(*ip)) {
        Reach::OwnNetwork
    } else {
        Reach::Never
    }
}

const METADATA_V4: [(Ipv4Addr, u32); 2] = [
    (Ipv4Addr::new(169, 254, 0, 0), 16),
    (Ipv4Addr::new(100, 100, 100, 200), 32),
];
const METADATA_V6: [(Ipv6Addr, u32); 3] = [
    (Ipv6Addr::new(0xfd00, 0x00c1, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0), 32),
    (Ipv6Addr::new(0xfd20, 0x00ce, 0, 0, 0, 0, 0, 0), 32),
];

fn is_metadata(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => METADATA_V4
            .iter()
            .any(|(start, bits)| ip.to_bits() >> (32 - bits) == start.to_bits() >> (32 - bits)),
        IpAddr::V6(ip) => METADATA_V6
            .iter()
            .any(|(start, bits)| ip.to_bits() >> (128 - bits) == start.to_bits() >> (128 - bits)),
    }
}

pub fn is_reachable_inside(ip: IpAddr) -> bool {
    !is_metadata(ip) && inside(ip)
}

fn inside(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => public_v4(ip) || own_network_v4(ip),
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(mapped) => is_reachable_inside(IpAddr::V4(mapped)),
            None => public_v6(ip) || own_network_v6(ip),
        },
    }
}

fn own_network_v4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    let is_shared = a == 100 && (64..128).contains(&b);
    ip.is_private() || is_shared
}

fn own_network_v6(ip: Ipv6Addr) -> bool {
    let segments = ip.segments();
    (segments[0] & 0xfe00) == 0xfc00
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let blocked = ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || a == 0
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 0 && c == 2)
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113)
        || a >= 240;
    !blocked
}

fn public_v6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return public_v4(mapped);
    }
    let segments = ip.segments();
    let embedded = |high: u16, low: u16| {
        let [a, b] = high.to_be_bytes();
        let [c, d] = low.to_be_bytes();
        Ipv4Addr::new(a, b, c, d)
    };
    let blocked = ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        || (segments[0] & 0xfe00) == 0xfc00
        || (segments[0] & 0xffc0) == 0xfe80
        || (segments[0] == 0x2001 && segments[1] == 0x0db8)
        || (segments[0] == 0x0064
            && segments[1] == 0xff9b
            && !public_v4(embedded(segments[6], segments[7])))
        || (segments[0] == 0x2002 && !public_v4(embedded(segments[1], segments[2])))
        || segments[..6] == [0; 6];
    !blocked
}

#[cfg(test)]
mod tests {
    use super::{Reach, is_public, is_reachable_inside, reach_of};

    #[test]
    fn a_name_is_judged_by_every_address_it_leads_to() {
        let judged = |addresses: &[&str]| {
            let parsed: Vec<_> = addresses.iter().map(|ip| ip.parse().unwrap()).collect();
            reach_of(&parsed)
        };
        assert_eq!(judged(&[]), Reach::Unresolved);
        assert_eq!(judged(&["1.1.1.1"]), Reach::Internet);
        assert_eq!(judged(&["1.1.1.1", "10.0.0.5"]), Reach::OwnNetwork);
        assert_eq!(judged(&["192.168.1.1"]), Reach::OwnNetwork);
        assert_eq!(judged(&["127.0.0.1", "::1"]), Reach::Never);
        assert_eq!(judged(&["169.254.169.254"]), Reach::Never);
    }

    #[test]
    fn private_loopback_link_local_and_metadata_addresses_are_not_public() {
        for address in [
            "127.0.0.1",
            "10.0.0.5",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "::1",
            "::",
            "fe80::1",
            "fd00:ec2::254",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "64:ff9b::a9fe:a9fe",
            "2002:7f00:1::",
        ] {
            assert!(!is_public(address.parse().unwrap()), "{address}");
        }
        for address in ["1.1.1.1", "8.8.8.8", "2606:4700:4700::1111"] {
            assert!(is_public(address.parse().unwrap()), "{address}");
        }
    }

    #[test]
    fn no_address_of_a_metadata_service_is_ever_reached() {
        for address in [
            "169.254.0.1",
            "169.254.169.254",
            "169.254.170.2",
            "::ffff:169.254.169.254",
            "100.100.100.200",
            "::ffff:100.100.100.200",
            "fd00:ec2::254",
            "fd00:ec2::23",
            "fd20:ce::254",
            "fd00:c1::a9fe:a9fe",
        ] {
            let address = address.parse().unwrap();
            assert!(!is_reachable_inside(address), "{address}");
            assert!(!is_public(address), "{address}");
        }
    }

    #[test]
    fn the_own_network_is_reachable_and_this_machine_and_metadata_never() {
        for address in [
            "10.0.0.5",
            "192.168.1.1",
            "100.64.0.1",
            "fd12::1",
            "1.1.1.1",
        ] {
            assert!(is_reachable_inside(address.parse().unwrap()), "{address}");
        }
        for address in [
            "127.0.0.1",
            "::1",
            "::ffff:127.0.0.1",
            "169.254.169.254",
            "100.100.100.200",
            "fd00:ec2::254",
            "fe80::1",
            "0.0.0.0",
            "224.0.0.1",
        ] {
            assert!(!is_reachable_inside(address.parse().unwrap()), "{address}");
        }
    }
}
