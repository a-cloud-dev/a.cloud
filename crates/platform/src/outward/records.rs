use acloud_runtime::{Exchange, Finding, KeyRecord, Records};
use hickory_resolver::proto::rr::{Name, RData, Record};

use super::names::lowered;
use super::sorted;

pub(super) fn shortest(records: &[Record]) -> u32 {
    records.iter().map(|record| record.ttl).min().unwrap_or(0)
}

fn host(name: &Name) -> String {
    lowered(&name.to_ascii())
}

pub(super) fn finding(found: &[Record]) -> Option<Finding> {
    let mut exchanges = Vec::new();
    let mut names = Vec::new();
    let mut keys = Vec::new();
    for record in found {
        match &record.data {
            RData::MX(exchange) => exchanges.push(Exchange {
                preference: exchange.preference,
                host: host(&exchange.exchange),
            }),
            RData::TXT(text) => {
                names.push(String::from_utf8_lossy(&text.txt_data.concat()).into_owned());
            }
            RData::PTR(name) => names.push(host(name)),
            RData::TLSA(key) => keys.push(KeyRecord {
                usage: key.cert_usage.into(),
                selector: key.selector.into(),
                matching: key.matching.into(),
                data: key.cert_data.clone(),
            }),
            _ => {}
        }
    }
    let records = if !exchanges.is_empty() {
        sorted(exchanges)
    } else if !names.is_empty() {
        Records::Names(names)
    } else if !keys.is_empty() {
        Records::Keys(keys)
    } else {
        return None;
    };
    Some(Finding {
        records,
        ttl: shortest(found),
        is_authentic: false,
    })
}
