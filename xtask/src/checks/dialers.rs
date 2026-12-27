use crate::error::Result;
use crate::lex::{self, Token};
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::test_code::{cfg_test_ranges, is_test_path};

const GUARD: &str = "crates/outbound/";
const MAY_DIAL: [(&str, &str); 10] = [
    (
        "server/src/identity/ssrf.rs",
        "puts the guard around the framework's HTTP client",
    ),
    (
        "server/src/services/s3.rs",
        "the bucket the operator configured",
    ),
    ("crates/s3/", "the bucket the operator configured"),
    (
        "server/src/console/healthcheck.rs",
        "asks this server on its own port",
    ),
    (
        "server/src/support/health.rs",
        "asks the services the operator configured",
    ),
    (
        "crates/core/src/events.rs",
        "the event bus the operator configured",
    ),
    (
        "crates/core/src/testing/",
        "stands in front of the test database",
    ),
    (
        "crates/store/src/bounded.rs",
        "the database the operator configured",
    ),
    (
        "crates/runtime/src/service/dial.rs",
        "dials exactly the addresses the outward rules returned",
    ),
    (
        "server/src/services/relay/session.rs",
        "the mail relay the administrator entered, until it dials through the guard",
    ),
];
const CLIENTS: [&str; 4] = ["Client", "ClientBuilder", "get", "post"];
const PROBLEM: &str = "a connection is made past the guard of crates/outbound";
const FIX: &str = "take a client or checked addresses from acloud_outbound::Policy, or add the file to MAY_DIAL in xtask with its reason.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    for file in repo.own_files("", &["rs"])? {
        let rel = file.rel.as_str();
        let is_product = rel.starts_with("crates/") || rel.starts_with("server/src/");
        let is_allowed =
            rel.starts_with(GUARD) || MAY_DIAL.iter().any(|(path, _)| rel.starts_with(path));
        if !is_product || is_allowed || is_test_path(rel) {
            continue;
        }
        findings.scanned += 1;
        for offset in dialers(&file.text) {
            findings.at(&file, offset, PROBLEM, FIX);
        }
    }
    Ok(findings)
}

fn dialers(text: &str) -> Vec<usize> {
    let Ok(tokens) = lex::tokens(text) else {
        return Vec::new();
    };
    let in_tests = cfg_test_ranges(&tokens);
    tokens
        .iter()
        .enumerate()
        .filter(|(index, _)| {
            !in_tests
                .iter()
                .any(|(open, close)| (*open..*close).contains(index))
        })
        .filter(|(index, token)| dials(&tokens, *index, token))
        .map(|(_, token)| token.start)
        .collect()
}

fn dials(tokens: &[Token], index: usize, token: &Token) -> bool {
    if token.is_ident("lettre")
        || token.is_ident("dns_resolver")
        || token.is_ident("SmtpClientBuilder")
    {
        return true;
    }
    if token.is_ident("TcpStream") || token.is_ident("SmtpClient") {
        return named_after(tokens, index).contains(&"connect");
    }
    let is_http_client = token.is_ident("reqwest")
        || (token.is_ident("client") && index >= 3 && tokens[index - 3].is_ident("http"));
    is_http_client
        && named_after(tokens, index)
            .iter()
            .any(|name| CLIENTS.contains(name))
}

fn named_after(tokens: &[Token], index: usize) -> Vec<&str> {
    let Some(next) = lex::after_colons(tokens, index) else {
        return Vec::new();
    };
    let end = if tokens[next].is_open('{') {
        lex::matching_close(tokens, next).unwrap_or(next)
    } else {
        next
    };
    tokens[next..=end].iter().filter_map(Token::ident).collect()
}

#[cfg(test)]
mod tests {
    use super::dialers;

    #[test]
    fn every_way_to_dial_is_found() {
        for text in [
            "use reqwest::Client;",
            "use laravel::http::client::reqwest::{Body, Client};",
            "fn a() { reqwest::get(url); }",
            "use laravel::http::client::{Client as Own, reqwest};",
            "fn a() { laravel::http::client::post(url); }",
            "use lettre::SmtpTransport;",
            "fn a() { SmtpClient::connect(at, wait); }",
            "use mail_send::SmtpClientBuilder;",
            "fn a() { TcpStream::connect(at); }",
            "fn a() { builder.dns_resolver(own); }",
        ] {
            assert!(!dialers(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn what_only_speaks_over_a_given_client_is_left_alone() {
        for text in [
            "use laravel::http::client::reqwest::{self, Method};",
            "use acloud_outbound::Client;",
            "use mail_send::{Credentials, SmtpClient};",
            "use laravel::http::client::StreamedResponse;",
            "#[cfg(test)]\nmod tests { fn a() { TcpStream::connect(at); } }",
        ] {
            assert_eq!(dialers(text), Vec::<usize>::new(), "{text}");
        }
    }
}
