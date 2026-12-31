use acloud_api::{ManageKeyView, ManageProblem};
use laravel::http::client::reqwest::{Url, redirect::Policy};
use laravel::http::client::{self, PendingRequest};
use laravel::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

const ADDRESS: &str = "ACLOUD_URL";
const KEY: &str = "ACLOUD_KEY";
const LONGEST_MINUTES: i64 = 10;
const PASSING: [&str; 2] = ["busy", "changed"];

pub(super) type Told<T> = Result<T, No>;

#[derive(Debug, Default)]
pub(super) struct No {
    pub(super) refusal: Option<String>,
    pub(super) sentences: Vec<String>,
    pub(super) is_passing: bool,
}

impl No {
    fn passing(self) -> Self {
        Self {
            is_passing: true,
            ..self
        }
    }
}

impl From<Vec<String>> for No {
    fn from(sentences: Vec<String>) -> Self {
        Self {
            sentences,
            ..Self::default()
        }
    }
}

pub(super) struct Door {
    address: String,
    key: String,
}

pub(super) fn told(sentence: impl Into<String>) -> No {
    vec![sentence.into()].into()
}

pub(super) fn something_else() -> No {
    told("a.cloud answered something else. Is it up to date?")
}

fn refused(status: u16, problem: ManageProblem) -> No {
    let ManageProblem {
        code,
        sentence,
        problems,
        ..
    } = problem;
    let is_all = problems.join(" ") == sentence;
    No {
        refusal: Some(if is_all { String::new() } else { sentence }),
        sentences: problems,
        is_passing: is_passing(status, &code),
    }
}

fn is_passing(status: u16, code: &str) -> bool {
    status == 429 || status >= 500 || PASSING.contains(&code)
}

fn is_this_machine(url: &Url) -> bool {
    matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

fn checked_address(address: &str) -> Told<String> {
    let url = Url::parse(address).map_err(|_| {
        told(format!(
            "{ADDRESS} is not an address like https://cloud.example.org."
        ))
    })?;
    if url.scheme() != "https" && !is_this_machine(&url) {
        return Err(told(format!(
            "{ADDRESS} must begin with https://, so that nobody on the way reads the key."
        )));
    }
    Ok(address.trim_end_matches('/').to_owned())
}

impl Door {
    pub(super) fn from_environment(read: impl Fn(&str) -> Option<String>) -> Told<Self> {
        let needed = |name: &str, what: &str| {
            let value = read(name).filter(|value| !value.trim().is_empty());
            value.ok_or_else(|| told(format!("Set {name} to {what}.")))
        };
        let address = needed(ADDRESS, "the address of your a.cloud")?;
        let key = needed(KEY, "a key from Admin, Managed from a file")?;
        Ok(Self {
            address: checked_address(address.trim())?,
            key: key.trim().to_owned(),
        })
    }

    fn ready(&self, request: PendingRequest) -> PendingRequest {
        request
            .token(&self.key)
            .accept_json()
            .timeout(LONGEST_MINUTES.minutes())
            .configure_transport(|transport| transport.redirect(Policy::none()))
    }

    async fn answered(&self, request: PendingRequest) -> Told<client::Response> {
        let answer = self.ready(request).await;
        let answer = answer.map_err(|error| {
            let error = error.to_string();
            told(format!("a.cloud does not answer: {error}")).passing()
        })?;
        if answer.successful() {
            return Ok(answer);
        }
        if let Ok(problem) = answer.json::<ManageProblem>() {
            return Err(refused(answer.status().as_u16(), problem));
        }
        let status = answer.status().as_u16();
        let said = told(match status {
            401 => "This key opens nothing. It may have ended or be meant for another network."
                .to_owned(),
            403 => "This key may not do that, or not from this network.".to_owned(),
            429 => "Too many wrong keys came from here. Wait a minute.".to_owned(),
            status => format!("a.cloud answered with an error ({status})."),
        });
        Err(if is_passing(status, "") {
            said.passing()
        } else {
            said
        })
    }

    pub(super) async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Told<T> {
        let request = client::get(format!("{}{path}", self.address)).query(query);
        let answer = self.answered(request).await?;
        answer.json().map_err(|_| something_else())
    }

    pub(super) async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Told<T> {
        let answer = self.send(path, body).await?;
        answer.json().map_err(|_| something_else())
    }

    pub(super) async fn send(&self, path: &str, body: &impl Serialize) -> Told<client::Response> {
        let request = client::post(format!("{}{path}", self.address)).json(body);
        self.answered(request).await
    }

    pub(super) async fn require_manager(&self, manager: Option<&str>) -> Told<()> {
        let Some(manager) = manager else {
            return Ok(());
        };
        let key: ManageKeyView = self.get("/manage/v1/key", &[]).await?;
        if key.manager == manager {
            return Ok(());
        }
        Err(told(format!(
            "The file belongs to {manager}, but the key is one of {}.",
            key.manager
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_administrator_ended_is_not_tried_again_by_itself() {
        let code_of = |code: &str| {
            let problem = serde_json::json!({ "code": code, "sentence": "No." });
            refused(409, serde_json::from_value(problem).expect("a problem")).is_passing
        };
        assert!(code_of("busy") && code_of("changed"));
        assert!(!code_of("ended"));
    }

    #[test]
    fn a_key_travels_only_over_https_or_inside_this_machine() {
        assert!(checked_address("https://cloud.example.org/").is_ok());
        assert!(checked_address("http://127.0.0.1:8000").is_ok());
        for wrong in [
            "http://cloud.example.org",
            "http://localhost.example.org",
            "cloud",
        ] {
            assert!(checked_address(wrong).is_err(), "{wrong}");
        }
    }
}
