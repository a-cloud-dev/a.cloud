use crate::{Error, Result};

pub const MAX_LOCAL_BYTES: usize = 64;
pub const MAX_DOMAIN_BYTES: usize = 255;
pub const MAX_ADDRESS_BYTES: usize = 320;
const MAX_LABEL_BYTES: usize = 63;
const LOCAL_SPECIALS: &str = "!#$%&'*+-/=?^_`{|}~.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedAddress {
    pub local: String,
    pub domain: String,
}

impl ParsedAddress {
    pub fn canonical(&self) -> String {
        format!("{}@{}", self.local, self.domain)
    }
}

fn invalid(reason: &str) -> Error {
    Error::invalid("address", reason)
}

fn check_local(local: &str) -> Result<()> {
    if local.is_empty() || local.len() > MAX_LOCAL_BYTES {
        return Err(invalid("the local part must be 1 to 64 octets"));
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return Err(invalid("misplaced dot in the local part"));
    }
    let is_plain = local
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || LOCAL_SPECIALS.contains(c));
    if is_plain {
        Ok(())
    } else {
        Err(invalid(
            "the local part has characters that are not allowed",
        ))
    }
}

fn check_label(label: &str) -> Result<()> {
    let is_ok = !label.is_empty()
        && label.len() <= MAX_LABEL_BYTES
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if is_ok {
        Ok(())
    } else {
        Err(invalid("the domain is not a valid host name"))
    }
}

pub(crate) fn check_domain(domain: &str) -> Result<()> {
    if domain.is_empty() || domain.len() > MAX_DOMAIN_BYTES {
        return Err(invalid("the domain must be 1 to 255 octets"));
    }
    domain.split('.').try_for_each(check_label)
}

pub fn parse_address(input: &str) -> Result<ParsedAddress> {
    if input.len() > MAX_ADDRESS_BYTES {
        return Err(invalid("the address is longer than 320 octets"));
    }
    if input.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(invalid("control characters and spaces are not allowed"));
    }
    let (local, domain) = input
        .rsplit_once('@')
        .ok_or_else(|| invalid("an address needs an @"))?;
    check_local(local)?;
    check_domain(domain)?;
    Ok(ParsedAddress {
        local: local.to_ascii_lowercase(),
        domain: domain.to_ascii_lowercase(),
    })
}
