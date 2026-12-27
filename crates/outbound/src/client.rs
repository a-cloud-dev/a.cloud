use std::fmt;
use std::time::Duration;

use reqwest::{Certificate, Method, RequestBuilder};

use crate::{Policy, Refused};

#[derive(Default)]
pub struct Settings {
    pub agent: &'static str,
    pub timeout: Option<Duration>,
    pub connect_timeout: Option<Duration>,
    pub only_roots: Vec<Certificate>,
}

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    policy: Policy,
}

impl Policy {
    pub fn client(&self, settings: Settings) -> reqwest::Result<Client> {
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .https_only(!self.takes_plain_http)
            .user_agent(settings.agent)
            .dns_resolver(self.resolver());
        if let Some(timeout) = settings.timeout {
            builder = builder.timeout(timeout);
        }
        if let Some(timeout) = settings.connect_timeout {
            builder = builder.connect_timeout(timeout);
        }
        if !settings.only_roots.is_empty() {
            builder = builder.tls_certs_only(settings.only_roots);
        }
        Ok(Client {
            http: builder.build()?,
            policy: self.clone(),
        })
    }
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client").finish_non_exhaustive()
    }
}

impl Client {
    pub fn request(&self, method: Method, url: &str) -> Result<RequestBuilder, Refused> {
        let url = self.policy.check(url)?;
        Ok(self.http.request(method, url))
    }
}
