use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use acloud_core::net::is_public as public;
use laravel::http::client::reqwest::dns::{Addrs, Name, Resolve, Resolving};
use laravel::http::client::{Client, reqwest};
use laravel::prelude::ToSpan;
use url::{Host, Url};

const BLOCKED_SUFFIXES: [&str; 5] = [".localhost", ".local", ".internal", ".localdomain", ".lan"];

#[derive(Clone, Copy, Debug, Default)]
pub struct NetworkPolicy {
    pub allow_private: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum UrlRefused {
    #[error("the address is not a valid URL")]
    Invalid,
    #[error("use an https:// address")]
    Insecure,
    #[error("addresses on private or local networks are not accepted")]
    Private,
    #[error("addresses with a user name or password are not accepted")]
    Credentials,
}

impl NetworkPolicy {
    pub fn check_url(self, raw: &str) -> Result<Url, UrlRefused> {
        let url = Url::parse(raw.trim()).map_err(|_| UrlRefused::Invalid)?;
        if !url.username().is_empty() || url.password().is_some() {
            return Err(UrlRefused::Credentials);
        }
        match url.scheme() {
            "https" => {}
            "http" if self.allow_private => {}
            _ => return Err(UrlRefused::Insecure),
        }
        if self.allow_private {
            return if url.host().is_some() {
                Ok(url)
            } else {
                Err(UrlRefused::Invalid)
            };
        }
        match url.host() {
            None => Err(UrlRefused::Invalid),
            Some(Host::Ipv4(ip)) => public(IpAddr::V4(ip))
                .then_some(url)
                .ok_or(UrlRefused::Private),
            Some(Host::Ipv6(ip)) => public(IpAddr::V6(ip))
                .then_some(url)
                .ok_or(UrlRefused::Private),
            Some(Host::Domain(name)) => {
                let name = name.trim_end_matches('.').to_lowercase();
                let local = !name.contains('.')
                    || BLOCKED_SUFFIXES.iter().any(|suffix| name.ends_with(suffix));
                if local {
                    return Err(UrlRefused::Private);
                }
                Ok(url)
            }
        }
    }

    pub fn client(self) -> Client {
        self.client_named("a.cloud-oidc")
    }

    pub fn client_named(self, agent: &str) -> Client {
        Client::new()
            .timeout(10.seconds())
            .connect_timeout(5.seconds())
            .user_agent(agent)
            .configure_transport(move |transport| {
                transport
                    .redirect(reqwest::redirect::Policy::none())
                    .no_proxy()
                    .dns_resolver(Arc::new(Guarded(self)))
            })
    }

    pub fn reqwest_client(self, agent: &str, timeout: Duration) -> Result<reqwest::Client, String> {
        reqwest::Client::builder()
            .timeout(timeout)
            .connect_timeout(Duration::from_secs(10))
            .user_agent(agent)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .dns_resolver(Arc::new(Guarded(self)))
            .build()
            .map_err(|error| error.to_string())
    }
}

struct Guarded(NetworkPolicy);

impl Resolve for Guarded {
    fn resolve(&self, name: Name) -> Resolving {
        let policy = self.0;
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let found: Vec<SocketAddr> =
                tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            let refused = found.is_empty()
                || (!policy.allow_private && found.iter().any(|a| !public(a.ip())));
            if refused {
                return Err("the host resolves to a private or unusable address".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRICT: NetworkPolicy = NetworkPolicy {
        allow_private: false,
    };

    #[test]
    fn refuses_private_literal_and_local_names() {
        for url in [
            "https://127.0.0.1/",
            "https://10.0.0.5/realms/x",
            "https://192.168.1.1/",
            "https://169.254.169.254/latest/meta-data",
            "https://100.64.0.1/",
            "https://[::1]/",
            "https://[fd00::1]/",
            "https://[::ffff:127.0.0.1]/",
            "https://[64:ff9b::7f00:1]/",
            "https://[2002:7f00:1::]/",
            "https://localhost/",
            "https://sso.localhost/",
            "https://keycloak/",
            "https://idp.internal/",
            "https://0.0.0.0/",
            "https://2130706433/",
        ] {
            assert_eq!(STRICT.check_url(url), Err(UrlRefused::Private), "{url}");
        }
    }

    #[test]
    fn refuses_plain_http_and_embedded_credentials() {
        assert_eq!(
            STRICT.check_url("http://login.example.com/"),
            Err(UrlRefused::Insecure)
        );
        assert_eq!(
            STRICT.check_url("ftp://login.example.com/"),
            Err(UrlRefused::Insecure)
        );
        assert_eq!(
            STRICT.check_url("https://user:pw@login.example.com/"),
            Err(UrlRefused::Credentials)
        );
        assert_eq!(STRICT.check_url("not a url"), Err(UrlRefused::Invalid));
    }

    #[test]
    fn accepts_public_https_issuers() {
        for url in [
            "https://accounts.google.com",
            "https://login.microsoftonline.com/tenant/v2.0",
            "https://8.8.8.8/",
            "https://sso.example.com:8443/realms/main",
        ] {
            assert!(STRICT.check_url(url).is_ok(), "{url}");
        }
    }

    #[test]
    fn private_networks_are_allowed_only_on_request() {
        let lax = NetworkPolicy {
            allow_private: true,
        };
        assert!(lax.check_url("http://127.0.0.1:8080/realms/test").is_ok());
        assert_eq!(lax.check_url("ftp://127.0.0.1/"), Err(UrlRefused::Insecure));
    }
}
