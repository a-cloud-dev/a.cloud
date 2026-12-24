use std::net::IpAddr;

const LONGEST_NAME: usize = 253;
const LONGEST_LABEL: usize = 63;
const INSIDE: [&str; 11] = [
    "local",
    "internal",
    "localhost",
    "localdomain",
    "home.arpa",
    "onion",
    "lan",
    "home",
    "corp",
    "intranet",
    "private",
];

pub(super) fn lowered(name: &str) -> String {
    name.strip_suffix('.').unwrap_or(name).to_ascii_lowercase()
}

pub(super) fn is_name(name: &str) -> bool {
    let labels: Vec<&str> = name.split('.').collect();
    let is_number = labels
        .last()
        .is_some_and(|last| last.bytes().all(|byte| byte.is_ascii_digit()));
    name.len() <= LONGEST_NAME
        && labels.len() > 1
        && !is_number
        && labels.iter().all(|label| is_label(label))
        && !INSIDE.iter().any(|inside| is_within(name, inside))
}

pub(super) fn is_within(name: &str, domain: &str) -> bool {
    let above = name.strip_suffix(domain);
    above.is_some_and(|above| above.ends_with('.') || above.is_empty())
}

fn is_label(label: &str) -> bool {
    (1..=LONGEST_LABEL).contains(&label.len())
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

pub(super) fn is_public_name(name: &str) -> bool {
    is_name(name) && !name.contains('_')
}

pub(super) fn reversed(address: IpAddr) -> String {
    match address {
        IpAddr::V4(address) => {
            let [a, b, c, d] = address.octets();
            format!("{d}.{c}.{b}.{a}.in-addr.arpa")
        }
        IpAddr::V6(address) => {
            let digits = format!("{:032x}", address.to_bits());
            let turned: Vec<String> = digits.chars().rev().map(String::from).collect();
            format!("{}.ip6.arpa", turned.join("."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_the_inside_and_addresses_are_no_names() {
        for name in [
            "",
            "localhost",
            "db",
            "printer.local",
            "metadata.google.internal",
            "router.home.arpa",
            "nas.lan",
            "db.corp",
            "a.localhost",
            "127.0.0.1",
            "a..b",
            ".example.org",
            "example.org ",
            "exämple.org",
        ] {
            assert!(!is_name(name), "{name}");
        }
        for name in ["example.org", "_25._tcp.mx.example.org", "notlocal.org"] {
            assert!(is_name(name), "{name}");
        }
        assert!(!is_public_name("_25._tcp.example.org"));
        assert_eq!(lowered("MX.Example.Org."), "mx.example.org");
    }

    #[test]
    fn an_address_is_asked_backwards() {
        let turned = |address: &str| reversed(address.parse().unwrap());
        assert_eq!(turned("192.0.2.7"), "7.2.0.192.in-addr.arpa");
        let new = turned("2001:db8::1");
        assert!(new.starts_with("1.0.0.0.") && new.ends_with("8.b.d.0.1.0.0.2.ip6.arpa"));
    }
}
