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
    axum::extract::State(proxies): axum::extract::State<TrustedProxies>,
    mut request: Request,
    next: Next,
) -> Response {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    if let Some(peer) = peer {
        let address = client_address(peer, request.headers(), &proxies);
        request
            .extensions_mut()
            .insert(acloud_dav::ClientAddress(address.to_string()));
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
