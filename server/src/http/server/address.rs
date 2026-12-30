use std::net::{IpAddr, SocketAddr};

use acloud_base::relayed;
use axum::extract::{ConnectInfo, Request};
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::Response;
use ipnet::IpNet;

#[derive(Clone)]
pub struct TrustedProxies(pub Vec<IpNet>);

impl TrustedProxies {
    fn trusts(&self, address: IpAddr) -> bool {
        self.0.iter().any(|network| network.contains(&address))
    }
}

#[derive(Clone)]
pub struct Edge {
    pub proxies: TrustedProxies,
    pub zone_header: String,
}

impl Edge {
    fn untrusted_relay(&self, peer: Option<IpAddr>, headers: &HeaderMap) -> Option<IpAddr> {
        let peer = peer?.to_canonical();
        let relays = headers.contains_key("x-forwarded-for");
        (relays && !self.proxies.trusts(peer)).then_some(peer)
    }

    fn drop_a_strangers_zone(&self, peer: Option<IpAddr>, headers: &mut HeaderMap) {
        if !peer.is_some_and(|peer| self.proxies.trusts(peer.to_canonical())) {
            headers.remove(self.zone_header.as_str());
        }
    }
}

pub fn client_address(peer: IpAddr, headers: &HeaderMap, proxies: &TrustedProxies) -> IpAddr {
    let peer = peer.to_canonical();
    if !proxies.trusts(peer) {
        return peer;
    }
    let mut outermost = peer;
    let forwarded = headers
        .get_all("x-forwarded-for")
        .iter()
        .flat_map(|value| value.to_str().unwrap_or("?").split(','));
    for entry in forwarded.collect::<Vec<_>>().into_iter().rev() {
        let Some(address) = address_of(entry.trim()) else {
            return outermost;
        };
        if !proxies.trusts(address) {
            return address;
        }
        outermost = address;
    }
    outermost
}

fn address_of(entry: &str) -> Option<IpAddr> {
    let address = entry
        .parse::<IpAddr>()
        .or_else(|_| entry.parse::<SocketAddr>().map(|socket| socket.ip()))
        .or_else(|_| entry.trim_matches(['[', ']']).parse::<IpAddr>());
    Some(address.ok()?.to_canonical())
}

pub async fn stamp_client_address(
    axum::extract::State(edge): axum::extract::State<Edge>,
    mut request: Request,
    next: Next,
) -> Response {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    edge.drop_a_strangers_zone(peer, request.headers_mut());
    let relay = edge.untrusted_relay(peer, request.headers());
    if let Some(peer) = peer {
        let address = client_address(peer, request.headers(), &edge.proxies);
        request
            .extensions_mut()
            .insert(acloud_rights::zones::ClientAddress(address.to_string()));
    }
    relayed::through(relay, next.run(request)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proxies() -> TrustedProxies {
        TrustedProxies(vec!["10.0.0.0/8".parse().expect("network")])
    }

    fn headers(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", value.parse().expect("header"));
        headers
    }

    #[test]
    fn only_a_trusted_proxy_names_a_zone() {
        let edge = Edge {
            proxies: proxies(),
            zone_header: "X-Acloud-Zone".to_owned(),
        };
        let claimed = || {
            let mut headers = HeaderMap::new();
            headers.insert("x-acloud-zone", "admin".parse().expect("header"));
            headers
        };
        let heard = |peer: Option<&str>| {
            let mut headers = claimed();
            let peer = peer.map(|peer| peer.parse().expect("ip"));
            edge.drop_a_strangers_zone(peer, &mut headers);
            headers.contains_key("x-acloud-zone")
        };

        assert!(heard(Some("10.1.2.3")));
        assert!(heard(Some("::ffff:10.1.2.3")));
        assert!(!heard(Some("203.0.113.9")));
        assert!(!heard(None));
    }

    #[test]
    fn ignores_forwarded_headers_from_untrusted_peers() {
        let peer: IpAddr = "203.0.113.9".parse().expect("ip");

        let found = client_address(peer, &headers("198.51.100.1"), &proxies());

        assert_eq!(found, peer);
    }

    #[test]
    fn takes_the_nearest_untrusted_hop_from_a_trusted_proxy() {
        let peer: IpAddr = "10.1.2.3".parse().expect("ip");

        let found = client_address(
            peer,
            &headers("6.6.6.6, 198.51.100.1, 10.9.9.9"),
            &proxies(),
        );

        assert_eq!(found, "198.51.100.1".parse::<IpAddr>().expect("ip"));
    }

    #[test]
    fn a_client_cannot_name_itself_in_front_of_what_the_proxy_added() {
        let peer = "10.0.0.1".parse().expect("address");
        for (value, expected) in [
            ("6.6.6.6, 198.51.100.7:443", "198.51.100.7"),
            ("6.6.6.6, [2001:db8::7]:443", "2001:db8::7"),
            ("6.6.6.6, unknown", "10.0.0.1"),
            ("6.6.6.6, unknown, 10.0.0.2", "10.0.0.2"),
        ] {
            let found = client_address(peer, &headers(value), &proxies());
            assert_eq!(found.to_string(), expected, "{value}");
        }
    }
}
