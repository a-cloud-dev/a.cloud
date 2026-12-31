use std::fmt;

use reqwest::header::HeaderValue;
use url::{Host, Origin, Url};

const LONGEST: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TokenFault {
    #[error("the token has characters that no token has")]
    Invalid,
    #[error("a token is only sent over https, or to the same computer")]
    Unencrypted,
    #[error("the stored token cannot be opened, enter it again")]
    Unreadable,
    #[error("the registry asks for a token")]
    Needed,
    #[error("the registry does not accept the token")]
    Refused,
    #[error("the token may not read this registry")]
    Forbidden,
    #[error("not found, or the token may not see it")]
    Unseen,
}

impl TokenFault {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Invalid => "registry_token_invalid",
            Self::Unencrypted => "registry_token_unencrypted",
            Self::Unreadable => "registry_token_unreadable",
            Self::Needed => "registry_token_needed",
            Self::Refused => "registry_token_refused",
            Self::Forbidden => "registry_token_forbidden",
            Self::Unseen => "registry_token_unseen",
        }
    }
}

#[derive(Clone)]
pub struct RegistryToken {
    origin: Origin,
    header: HeaderValue,
}

impl fmt::Debug for RegistryToken {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "RegistryToken({})", self.origin())
    }
}

impl RegistryToken {
    pub fn new(registry: &str, token: &str) -> Result<Self, TokenFault> {
        let token = token.trim();
        let is_plain = (1..=LONGEST).contains(&token.len())
            && token.bytes().all(|byte| byte.is_ascii_graphic());
        if !is_plain {
            return Err(TokenFault::Invalid);
        }
        let address = Url::parse(registry.trim()).map_err(|_| TokenFault::Unencrypted)?;
        if !keeps_a_secret(&address) {
            return Err(TokenFault::Unencrypted);
        }
        let mut header =
            HeaderValue::from_str(&format!("Bearer {token}")).map_err(|_| TokenFault::Invalid)?;
        header.set_sensitive(true);
        Ok(Self {
            origin: address.origin(),
            header,
        })
    }

    pub fn origin(&self) -> String {
        self.origin.ascii_serialization()
    }

    pub(super) fn header_for(&self, target: &Url) -> Option<HeaderValue> {
        (self.origin == target.origin()).then(|| self.header.clone())
    }
}

fn keeps_a_secret(address: &Url) -> bool {
    match address.scheme() {
        "https" => true,
        "http" => is_this_computer(address),
        _ => false,
    }
}

fn is_this_computer(address: &Url) -> bool {
    match address.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        Some(Host::Domain(name)) => name == "localhost",
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{LONGEST, RegistryToken, TokenFault};

    const TOKEN: &str = "read-me-7";

    #[test]
    fn a_token_is_for_https_and_for_the_same_computer() {
        for address in [
            "https://apps.example/index.json",
            "http://127.0.0.1:7/index.json",
            "http://[::1]:7/index.json",
            "http://localhost:7/index.json",
        ] {
            assert!(RegistryToken::new(address, TOKEN).is_ok(), "{address}");
        }
        for address in [
            "http://apps.example/index.json",
            "http://192.168.1.4/index.json",
            "http://localhost.example/index.json",
            "http://127.0.0.1.example/index.json",
            "http://0.0.0.0/index.json",
            "ftp://127.0.0.1/index.json",
            "index.json",
        ] {
            let refused = RegistryToken::new(address, TOKEN).err();
            assert_eq!(refused, Some(TokenFault::Unencrypted), "{address}");
        }
    }

    #[test]
    fn what_cannot_be_a_token_is_refused() {
        let long = "a".repeat(LONGEST + 1);
        for token in ["", "  ", "two words", "a\r\nx-other: 1", "\u{e4}", &long] {
            let refused = RegistryToken::new("https://apps.example", token).err();
            assert_eq!(refused, Some(TokenFault::Invalid));
        }
    }

    #[test]
    fn a_token_never_shows_itself() {
        let token = RegistryToken::new("https://apps.example/index.json", TOKEN).expect("a token");
        assert_eq!(format!("{token:?}"), "RegistryToken(https://apps.example)");
    }
}
