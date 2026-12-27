use std::collections::BTreeSet;
use std::io;
use std::net::{IpAddr, SocketAddr};

use acloud_platform::testing::rdata::tlsa::{CertUsage, Matching, Selector};
use acloud_platform::testing::rdata::{A, AAAA, MX, PTR, TLSA, TXT};
use acloud_platform::testing::{Name, RData, RecordType, TTL, resolver_of};
use acloud_platform::{Outward, Surroundings};
use acloud_rights::zones::{ZoneSnapshot, parse_cidr};
use acloud_runtime::{Failure, Finding, LookupKind, Records};

fn name(text: &str) -> Name {
    Name::from_ascii(text).unwrap()
}

fn exchange(preference: u16, host: &str) -> RData {
    RData::MX(MX::new(preference, name(host)))
}

fn a(text: &str) -> RData {
    RData::A(A(text.parse().unwrap()))
}

fn aaaa(text: &str) -> RData {
    RData::AAAA(AAAA(text.parse().unwrap()))
}

fn zone(asked: &str, kind: RecordType) -> Vec<RData> {
    match (asked, kind) {
        ("mail.test.", RecordType::MX) => vec![
            exchange(20, "Later.Mail.Test."),
            exchange(10, "one.mail.test."),
            exchange(10, "two.mail.test."),
        ],
        ("odd.test.", RecordType::MX) => vec![exchange(0, "."), exchange(5, "mx.odd.test.")],
        ("silent.test.", RecordType::MX) => vec![exchange(0, ".")],
        ("mail.test.", RecordType::TXT) => {
            let parts: [&[u8]; 2] = [b"v=spf1 ", b"-all"];
            vec![RData::TXT(TXT::try_new(parts.into_iter()).expect("a text"))]
        }
        ("_25._tcp.mail.test.", RecordType::TLSA) => vec![RData::TLSA(TLSA::new(
            CertUsage::DaneEe,
            Selector::Spki,
            Matching::Sha256,
            vec![7; 32],
        ))],
        ("8.8.8.8.in-addr.arpa.", RecordType::PTR) => vec![RData::PTR(PTR(name("dns.test.")))],
        ("mail.test.", RecordType::A) => vec![a("1.1.1.1"), a("10.0.0.5")],
        ("mail.test.", RecordType::AAAA) => vec![aaaa("2606:4700::1111"), aaaa("::ffff:10.0.0.6")],
        ("inside.test.", RecordType::A) => vec![a("10.0.0.5"), a("169.254.169.254")],
        ("inside.test.", RecordType::AAAA) => vec![aaaa("::1"), aaaa("fd00:ec2::254")],
        ("listed.test.", RecordType::A) => vec![a("127.0.0.2")],
        ("half.test." | "cloud.test.", RecordType::A) => vec![a("1.1.1.1")],
        ("beside.test.", RecordType::A) => vec![a("9.9.9.10")],
        ("beside.test.", RecordType::AAAA) => vec![aaaa("2002:909:90a::1")],
        ("office.test." | "www.office.test.", RecordType::A) => vec![a("9.9.10.1")],
        ("db.office.test.", RecordType::A) => vec![a("9.9.10.2"), a("10.0.0.7")],
        ("office.test." | "db.office.test." | "key._domainkey.office.test.", RecordType::TXT) => {
            let parts: [&[u8]; 1] = [b"v=spf1 mx -all"];
            vec![RData::TXT(TXT::try_new(parts.into_iter()).expect("a text"))]
        }
        ("beyond.test.", RecordType::A) => vec![a("9.9.10.1")],
        ("1.10.9.9.in-addr.arpa.", RecordType::PTR) => vec![
            RData::PTR(PTR(name("db.office.test."))),
            RData::PTR(PTR(name("www.office.test."))),
            RData::PTR(PTR(name("nas.lan."))),
        ],
        _ => Vec::new(),
    }
}

fn answers(asked: &str, kind: RecordType) -> Option<Vec<RData>> {
    match (asked, kind) {
        ("broken.test.", _) | ("torn.test.", RecordType::AAAA) => None,
        _ => Some(zone(asked, kind)),
    }
}

fn open() -> ZoneSnapshot {
    ZoneSnapshot::default()
}

async fn outward() -> Outward {
    Outward::new(resolver_of(answers).await, acloud_base::net::is_public)
}

async fn found(kind: LookupKind, asked: &str) -> Finding {
    let answer = outward().await.look_up(kind, asked, &open()).await;
    answer.unwrap().unwrap()
}

fn hosts(records: &Records) -> Vec<&str> {
    let Records::Exchanges(found) = records else {
        panic!("{records:?}");
    };
    found.iter().map(|one| one.host.as_str()).collect()
}

#[tokio::test]
async fn servers_for_mail_come_by_preference_and_equal_ones_in_any_order() {
    let outward = outward().await;
    let mut first = BTreeSet::new();
    for _ in 0..64 {
        let answer = outward.look_up(LookupKind::Mx, "MAIL.test", &open()).await;
        let answer = answer.unwrap().unwrap();
        assert!((1..=TTL).contains(&answer.ttl));
        assert!(!answer.is_authentic);
        let order = hosts(&answer.records);
        assert_eq!(order[2], "later.mail.test");
        first.insert(order[0].to_owned());
    }
    assert_eq!(first.len(), 2);
}

#[tokio::test]
async fn a_domain_that_takes_no_mail_says_so() {
    let answer = found(LookupKind::Mx, "silent.test").await;
    assert_eq!(answer.records, Records::NoExchange);
    let odd = found(LookupKind::Mx, "odd.test").await;
    assert_eq!(hosts(&odd.records), ["mx.odd.test"]);
}

#[tokio::test]
async fn nothing_there_is_not_the_same_as_no_answer() {
    let outward = outward().await;
    let kinds = [LookupKind::Mx, LookupKind::Txt, LookupKind::Addresses];
    for kind in kinds {
        assert_eq!(
            outward.look_up(kind, "nothing.test", &open()).await,
            Ok(None)
        );
        let broken = outward.look_up(kind, "broken.test", &open()).await;
        assert!(matches!(broken, Err(Failure::Unavailable(_))), "{broken:?}");
    }
    let half = outward
        .look_up(LookupKind::Addresses, "torn.test", &open())
        .await;
    assert!(matches!(half, Err(Failure::Unavailable(_))), "{half:?}");
}

#[tokio::test]
async fn texts_keys_and_names_of_addresses_are_read() {
    let text = found(LookupKind::Txt, "mail.test").await;
    assert_eq!(text.records, Records::Names(vec!["v=spf1 -all".to_owned()]));
    let name = found(LookupKind::Ptr, "8.8.8.8").await;
    assert_eq!(name.records, Records::Names(vec!["dns.test".to_owned()]));
    let Records::Keys(keys) = found(LookupKind::Tlsa, "_25._tcp.mail.test").await.records else {
        panic!("no keys");
    };
    let key = &keys[0];
    assert_eq!((key.usage, key.selector, key.matching), (3, 1, 1));
    assert_eq!(key.data, [7; 32]);
}

#[tokio::test]
async fn a_name_with_an_address_of_the_inside_is_shown_without_it_and_never_reached() {
    let outward = outward().await;
    let shown = found(LookupKind::Addresses, "mail.test").await;
    let expected = ["1.1.1.1", "2606:4700::1111"].map(str::to_owned);
    assert_eq!(shown.records, Records::Names(expected.to_vec()));
    let hidden = outward
        .look_up(LookupKind::Addresses, "inside.test", &open())
        .await;
    assert_eq!(hidden, Ok(None));

    let mixed = outward.route("mail.test", 25, &open()).await;
    assert_eq!(mixed.err(), Some(Failure::Missing));
    let route = outward.route("Half.Test.", 25, &open()).await.unwrap();
    assert_eq!(
        route.addresses,
        ["1.1.1.1:25".parse::<SocketAddr>().unwrap()]
    );
    assert_eq!(route.server_name, "half.test");
    let inside = outward.route("inside.test", 25, &open()).await;
    assert_eq!(inside.err(), Some(Failure::Missing));
    let own = outward.look_up(LookupKind::Ptr, "10.0.0.5", &open()).await;
    assert_eq!(own, Ok(None));
    let mapped = outward
        .look_up(LookupKind::Ptr, "::ffff:10.0.0.5", &open())
        .await;
    assert_eq!(mapped, Ok(None));
}

#[tokio::test]
async fn a_block_list_answers_with_an_address_of_this_machine() {
    let answer = found(LookupKind::Addresses, "listed.test").await;
    assert_eq!(answer.records, Records::Names(vec!["127.0.0.2".to_owned()]));
    let reached = outward().await.route("listed.test", 25, &open()).await;
    assert_eq!(reached.err(), Some(Failure::Missing));
}

#[tokio::test]
async fn a_name_that_leads_nowhere_an_address_and_port_nought_are_no_target() {
    let outward = outward().await;
    let outcome = async |host: &str, port| outward.route(host, port, &open()).await.err();
    assert_eq!(outcome("nothing.test", 25).await, Some(Failure::Missing));
    assert_eq!(outcome("half.test", 0).await, Some(Failure::Invalid));
    for host in ["127.0.0.1", "[::1]", "db", "db.local", "_x.half.test"] {
        assert_eq!(outcome(host, 25).await, Some(Failure::Invalid), "{host}");
    }
    let broken = outcome("broken.test", 25).await;
    assert!(matches!(broken, Some(Failure::Unavailable(_))));
    assert!(outward.route("half.test", 25, &open()).await.is_ok());
}

#[tokio::test]
async fn the_address_is_judged_by_the_rule_it_was_given() {
    let own: fn(IpAddr) -> bool = |address| address.is_loopback();
    let outward = Outward::new(resolver_of(answers).await, own);
    let route = outward.route("listed.test", 25, &open()).await.unwrap();
    assert_eq!(route.addresses, ["127.0.0.2:25".parse().unwrap()]);
}

fn beside_a_public_network() -> io::Result<Vec<ipnet::IpNet>> {
    Ok(vec!["9.9.9.9/24".parse().expect("a network")])
}

fn no_interfaces() -> io::Result<Vec<ipnet::IpNet>> {
    Err(io::Error::other("nobody knows"))
}

async fn missing(outward: &Outward, host: &str) -> bool {
    let shown = outward.look_up(LookupKind::Addresses, host, &open()).await;
    let route = outward.route(host, 25, &open()).await;
    shown == Ok(None) && route.err() == Some(Failure::Missing)
}

#[tokio::test]
async fn public_addresses_of_this_server_and_beside_it_are_never_reached() {
    let near = Surroundings::new(beside_a_public_network, Some("cloud.test".to_owned()));
    let outward = outward().await.beside(near);

    assert!(missing(&outward, "beside.test").await);
    assert!(missing(&outward, "half.test").await);
    let asked = outward.look_up(LookupKind::Ptr, "9.9.9.200", &open()).await;
    assert_eq!(asked, Ok(None));
    assert!(outward.route("beyond.test", 25, &open()).await.is_ok());
}

#[tokio::test]
async fn nothing_is_reached_while_the_own_addresses_are_not_known() {
    let blind = Surroundings::new(no_interfaces, None);
    let nameless = Surroundings::new(|| Ok(Vec::new()), Some("broken.test".to_owned()));
    for unknown in [blind, nameless] {
        let outward = outward().await.beside(unknown);
        let route = outward.route("half.test", 25, &open()).await;
        assert!(matches!(route.err(), Some(Failure::Unavailable(_))));
    }
}

#[tokio::test]
async fn networks_an_administrator_named_are_refused_in_every_form() {
    let refused = ZoneSnapshot {
        refused: vec![parse_cidr("9.9.9.0/24").unwrap()],
        ..ZoneSnapshot::default()
    };
    let outward = outward().await;
    assert!(outward.route("beside.test", 25, &open()).await.is_ok());

    let route = outward.route("beside.test", 25, &refused).await;

    assert_eq!(route.err(), Some(Failure::Missing));
    assert!(outward.route("beyond.test", 25, &refused).await.is_ok());
}

#[tokio::test]
async fn names_of_the_own_network_are_not_told() {
    let outward = outward().await.within(vec!["office.test".to_owned()]);
    let text = async |name| outward.look_up(LookupKind::Txt, name, &open()).await;

    assert_eq!(text("db.office.test").await, Err(Failure::Denied));
    assert_eq!(text("nas.lan").await, Err(Failure::Invalid));
    for told in ["office.test", "key._domainkey.office.test", "mail.test"] {
        assert!(matches!(text(told).await, Ok(Some(_))), "{told}");
    }
    let names = outward.look_up(LookupKind::Ptr, "9.9.10.1", &open()).await;
    let names = names.unwrap().unwrap().records;
    assert_eq!(names, Records::Names(vec!["www.office.test".to_owned()]));
}

#[tokio::test]
async fn why_a_lookup_failed_stays_with_the_server() {
    let answer = outward()
        .await
        .look_up(LookupKind::Mx, "broken.test", &open())
        .await;
    let Err(Failure::Unavailable(reason)) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(
        reason,
        "the names of the internet cannot be asked right now"
    );
}
