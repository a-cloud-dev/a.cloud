use std::time::Duration;

use acloud_outbound::{Client, Policy, Refused, Settings};
use laravel::http::client::{Client as HttpClient, PendingRequest, reqwest};
use laravel::prelude::ToSpan;

#[derive(Clone, Copy, Debug, Default)]
pub struct NetworkPolicy {
    pub allow_private: bool,
}

#[derive(Clone)]
pub struct Guarded {
    client: HttpClient,
    policy: Policy,
}

impl NetworkPolicy {
    pub fn policy(self) -> Policy {
        if self.allow_private {
            Policy::chosen_by_an_administrator()
        } else {
            Policy::public()
        }
    }

    pub fn framework_client(self) -> Guarded {
        let policy = self.policy();
        let resolver = policy.resolver();
        let client = HttpClient::new()
            .timeout(10.seconds())
            .connect_timeout(5.seconds())
            .user_agent("a.cloud-oidc")
            .configure_transport(move |transport| {
                transport
                    .redirect(reqwest::redirect::Policy::none())
                    .no_proxy()
                    .dns_resolver(resolver.clone())
            });
        Guarded { client, policy }
    }

    pub fn client(self, agent: &'static str, timeout: Duration) -> Result<Client, String> {
        self.policy()
            .client(Settings {
                agent,
                timeout: Some(timeout),
                connect_timeout: Some(Duration::from_secs(10)),
                ..Settings::default()
            })
            .map_err(|error| error.to_string())
    }
}

impl Guarded {
    pub fn get(&self, url: &str) -> Result<PendingRequest, Refused> {
        self.policy.check(url)?;
        Ok(self.client.get(url))
    }

    pub fn post(&self, url: &str) -> Result<PendingRequest, Refused> {
        self.policy.check(url)?;
        Ok(self.client.post(url))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_literal_inside_address_is_refused_before_a_request_exists() {
        let guarded = NetworkPolicy::default().framework_client();
        for url in [
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://[::ffff:127.0.0.1]/",
            "https://[64:ff9b::7f00:1]/",
            "https://2130706433/",
        ] {
            assert!(guarded.get(url).is_err(), "{url}");
            assert!(guarded.post(url).is_err(), "{url}");
        }
    }
}
