use std::net::{IpAddr, SocketAddr};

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
    let forwarded: Vec<IpAddr> = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(|entry| entry.trim().parse::<IpAddr>().ok())
        .map(|address| address.to_canonical())
        .collect();

    forwarded
        .iter()
        .rev()
        .find(|address| !proxies.trusts(**address))
        .or_else(|| forwarded.first())
        .copied()
        .unwrap_or(peer)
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
    if let Some(peer) = peer {
        let address = client_address(peer, request.headers(), &edge.proxies);
        request
            .extensions_mut()
            .insert(acloud_rights::zones::ClientAddress(address.to_string()));
    }
    next.run(request).await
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
}
