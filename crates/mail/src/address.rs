use acloud_base::{Error, Result};

const MAX_LOCAL_BYTES: usize = 64;
const MAX_DOMAIN_BYTES: usize = 255;
const MAX_LABEL_BYTES: usize = 63;
const LOCAL_SPECIALS: &str = "!#$%&'*+-/=?^_`{|}~.";

fn local_fault(local: &str) -> Option<&'static str> {
    if local.is_empty() || local.len() > MAX_LOCAL_BYTES {
        return Some("the local part must be 1 to 64 octets");
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return Some("misplaced dot in the local part");
    }
    let is_plain = local
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || LOCAL_SPECIALS.contains(c));
    (!is_plain).then_some("the local part has characters that are not allowed")
}

fn is_label(label: &str) -> bool {
    (1..=MAX_LABEL_BYTES).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn domain_fault(domain: &str) -> Option<&'static str> {
    if domain.is_empty() || domain.len() > MAX_DOMAIN_BYTES {
        return Some("the domain must be 1 to 255 octets");
    }
    (!domain.split('.').all(is_label)).then_some("the domain is not a valid host name")
}

pub fn parse_address(input: &str) -> Result<String> {
    let fault = match input.rsplit_once('@') {
        Some((local, domain)) => local_fault(local).or_else(|| domain_fault(domain)),
        None => Some("an address needs an @"),
    };
    match fault {
        Some(reason) => Err(Error::invalid("address", reason)),
        None => Ok(input.to_ascii_lowercase()),
    }
}
