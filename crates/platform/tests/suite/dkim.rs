use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use mail_auth::dkim::DomainKey;
use mail_auth::dns::TxtRecordParser;
use mail_auth::{
    AuthenticatedMessage, DkimResult, DnsCache, MessageAuthenticator, Mx, Negative, Parameters,
    RecordSet, ResolverCache, TxtRecord,
};
use sha2::{Digest, Sha256};

const BODY: &str = "Hello.\r\n";
const HEADERS: [(&str, &str); 3] = [
    ("From", "joe@example.test"),
    ("To", "suzie@example.test"),
    ("Subject", "Dinner"),
];

pub struct Held<K, V>(Mutex<HashMap<K, V>>);

impl<K, V> Default for Held<K, V> {
    fn default() -> Self {
        Self(Mutex::new(HashMap::new()))
    }
}

impl<K: Hash + Eq, V: Clone> ResolverCache<K, V> for Held<K, V> {
    fn get<Q>(&self, name: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.0.lock().unwrap().get(name).cloned()
    }

    fn remove<Q>(&self, name: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.0.lock().unwrap().remove(name)
    }

    fn insert(&self, key: K, value: V, _: Instant) {
        self.0.lock().unwrap().insert(key, value);
    }
}

type Answer<T> = Result<RecordSet<T>, Negative>;

#[derive(Default)]
pub struct Dns {
    txt: Held<Box<str>, TxtRecord>,
    mx: Held<Box<str>, Answer<Mx>>,
    ipv4: Held<Box<str>, Answer<Ipv4Addr>>,
    ipv6: Held<Box<str>, Answer<Ipv6Addr>>,
    ptr: Held<IpAddr, Answer<Box<str>>>,
}

impl DnsCache for Dns {
    type Txt = Held<Box<str>, TxtRecord>;
    type Mx = Held<Box<str>, Answer<Mx>>;
    type Ipv4 = Held<Box<str>, Answer<Ipv4Addr>>;
    type Ipv6 = Held<Box<str>, Answer<Ipv6Addr>>;
    type Ptr = Held<IpAddr, Answer<Box<str>>>;

    fn txt(&self) -> Option<&Self::Txt> {
        Some(&self.txt)
    }

    fn mx(&self) -> Option<&Self::Mx> {
        Some(&self.mx)
    }

    fn ipv4(&self) -> Option<&Self::Ipv4> {
        Some(&self.ipv4)
    }

    fn ipv6(&self) -> Option<&Self::Ipv6> {
        Some(&self.ipv6)
    }

    fn ptr(&self) -> Option<&Self::Ptr> {
        Some(&self.ptr)
    }
}

impl Dns {
    pub fn with(selector: &str, public: &str) -> Self {
        let dns = Self::default();
        let record = format!("v=DKIM1; k=rsa; p={public}");
        let key = DomainKey::parse(record.as_bytes()).unwrap();
        let name = format!("{selector}._domainkey.example.test.");
        let found = TxtRecord::DomainKey(Arc::new(key));
        dns.txt.insert(name.into_boxed_str(), found, Instant::now());
        dns
    }
}

pub async fn letter_signed_by(selector: &str, sign: impl AsyncFnOnce(String) -> String) -> String {
    let body = STANDARD.encode(Sha256::digest(BODY));
    let value = format!(
        "v=1; a=rsa-sha256; c=relaxed/relaxed; d=example.test; s={selector}; \
         h=from:to:subject; bh={body}; b="
    );
    let canonical: String = HEADERS
        .iter()
        .map(|(name, value)| format!("{}:{value}\r\n", name.to_ascii_lowercase()))
        .collect();
    let signature = sign(format!("{canonical}dkim-signature:{value}")).await;
    let plain: String = HEADERS
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    format!("DKIM-Signature: {value}{signature}\r\n{plain}\r\n{BODY}")
}

pub async fn is_passing(message: &str, dns: &Dns) -> bool {
    let authenticator = MessageAuthenticator::new_cloudflare_tls().unwrap();
    let parsed = AuthenticatedMessage::parse(message.as_bytes()).unwrap();
    let found = authenticator
        .verify_dkim(Parameters::new(&parsed).with_cache(dns))
        .await;
    !found.is_empty() && found.iter().all(|one| one.result() == &DkimResult::Pass)
}
