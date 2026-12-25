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
const ANSWER: &[u8] = b"http";
const LATE_ANSWER: &[u8] = b"http/";
const OLD_ANSWER: &[u8] = b"icy ";
const MOST_SKIPPED: usize = 4;
const FARTHEST_ANSWER: usize = 16;
const MOST_LOOKED_AT: usize = FARTHEST_ANSWER + LATE_ANSWER.len();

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

#[derive(Default)]
pub(super) struct Answer(Vec<u8>);

impl Answer {
    pub(super) fn goes_on(&mut self, bytes: &[u8]) -> Start {
        let mut bytes = bytes;
        if self.0.is_empty() {
            let blank = bytes.iter().take_while(|byte| b"\r\n".contains(byte));
            bytes = &bytes[blank.count()..];
        }
        let room = MOST_LOOKED_AT - self.0.len();
        self.0.extend(bytes.iter().take(room));
        let near = (0..=MOST_SKIPPED).map(|from| self.reads(from, ANSWER));
        let late = (MOST_SKIPPED + 1..=FARTHEST_ANSWER).map(|from| self.reads(from, LATE_ANSWER));
        let old = (0..=FARTHEST_ANSWER).map(|from| self.reads(from, OLD_ANSWER));
        let found: Vec<Option<bool>> = near.chain(late).chain(old).collect();
        if found.contains(&Some(true)) {
            Start::Browser
        } else if found.contains(&Some(false)) {
            Start::Undecided
        } else {
            Start::Other
        }
    }

    fn reads(&self, from: usize, word: &[u8]) -> Option<bool> {
        let rest = self.0.get(from..).unwrap_or_default();
        let length = rest.len().min(word.len());
        rest[..length]
            .eq_ignore_ascii_case(&word[..length])
            .then_some(length == word.len())
    }
}

pub(super) fn is_of_the_web(protocol: &[u8]) -> bool {
    let families: [&[u8]; 4] = [b"http/", b"spdy/", b"h2", b"h3"];
    families.iter().any(|family| protocol.starts_with(family))
}

#[cfg(test)]
mod tests {
    use super::{Answer, Start, is_of_the_web, start};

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
    fn an_answer_a_browser_would_show_is_known_however_it_is_cut() {
        for answer in [
            &b"HTTP/1.1 200 OK"[..],
            b"icy 200",
            b"xxxxhTtP",
            b"\r\n\n\r\r\nHTTP",
            b"xxxxxHTTP/1.1 200 OK",
            b"xxxxxxxxxxxxxxxxhttp/1.1",
            b"xxxxxxxxxxxxxxxxICY 200",
        ] {
            for cut in 0..answer.len() {
                let mut heard = Answer::default();
                let first = heard.goes_on(&answer[..cut]);
                let is_known =
                    first == Start::Browser || heard.goes_on(&answer[cut..]) == Start::Browser;
                assert!(is_known, "{answer:?} cut at {cut}");
            }
        }
        for greeting in [
            &b"220 mail ready\r\n"[..],
            b"* OK ready",
            b"SSH-2.0-x",
            b"+OK\r\n",
            b"xxxxxHTTP:",
            b"xxxxxxxxxxxxxxxxxHTTP/1.1",
        ] {
            assert_ne!(
                Answer::default().goes_on(greeting),
                Start::Browser,
                "{greeting:?}"
            );
        }
        let long = b"220 mail.example.org ESMTP ready\r\n";
        assert_eq!(Answer::default().goes_on(long), Start::Other);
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
