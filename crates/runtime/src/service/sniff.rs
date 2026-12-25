const METHODS: [&[u8]; 9] = [
    b"GET ",
    b"HEAD ",
    b"POST ",
    b"PUT ",
    b"DELETE ",
    b"OPTIONS ",
    b"PATCH ",
    b"TRACE ",
    b"PRI ",
];
const TARGETS: &[u8] = b"/*";
const ENCRYPTION: &[u8] = &[0x16, 0x03];

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Start {
    Browser,
    Undecided,
    Other,
}

pub(super) fn start(bytes: &[u8]) -> Start {
    if ENCRYPTION.starts_with(bytes) && bytes.len() < ENCRYPTION.len() {
        return Start::Undecided;
    }
    if bytes.starts_with(ENCRYPTION) {
        return Start::Browser;
    }
    for method in METHODS {
        if method.starts_with(bytes) {
            return Start::Undecided;
        }
        if let Some(target) = bytes.strip_prefix(method) {
            return match target.first() {
                Some(first) if TARGETS.contains(first) => Start::Browser,
                _ => Start::Other,
            };
        }
    }
    Start::Other
}

pub(super) fn is_of_the_web(protocol: &[u8]) -> bool {
    let families: [&[u8]; 4] = [b"http/", b"spdy/", b"h2", b"h3"];
    families.iter().any(|family| protocol.starts_with(family))
}

#[cfg(test)]
mod tests {
    use super::{Start, is_of_the_web, start};

    #[test]
    fn only_what_a_browser_begins_with_counts_as_one() {
        for bytes in [
            &b"GET /"[..],
            b"POST /login",
            b"OPTIONS *",
            b"PRI * HTTP/2.0",
            b"\x16\x03\x01",
        ] {
            assert_eq!(start(bytes), Start::Browser, "{bytes:?}");
        }
        for bytes in [&b""[..], b"G", b"GET", b"GET ", b"DELE", b"\x16"] {
            assert_eq!(start(bytes), Start::Undecided, "{bytes:?}");
        }
        for bytes in [
            &b"GETS"[..],
            b"OPTIONS sip:room",
            b"EHLO x",
            b"a1 LOGIN",
            b"\x16\x04",
        ] {
            assert_eq!(start(bytes), Start::Other, "{bytes:?}");
        }
    }

    #[test]
    fn the_protocols_of_the_web_are_told_from_others() {
        for protocol in [&b"h2"[..], b"h2c", b"h3", b"h3-29", b"http/1.1", b"spdy/3"] {
            assert!(is_of_the_web(protocol), "{protocol:?}");
        }
        for protocol in [&b"imap"[..], b"smtp", b"acme-chat/2", b"xmpp-client"] {
            assert!(!is_of_the_web(protocol), "{protocol:?}");
        }
    }
}
