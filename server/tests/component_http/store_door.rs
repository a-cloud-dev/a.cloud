use std::sync::{Arc, Mutex};

use axum::http::HeaderMap;

#[derive(Clone, Default)]
pub struct Door(Arc<Mutex<Asked>>);

#[derive(Default)]
struct Asked {
    wanted: Option<String>,
    heard: Vec<(String, Option<String>)>,
}

impl Door {
    pub fn asks_for(&self, token: &str) {
        self.0.lock().expect("door").wanted = Some(format!("Bearer {token}"));
    }

    pub fn heard(&self) -> Vec<(String, Option<String>)> {
        std::mem::take(&mut self.0.lock().expect("door").heard)
    }

    pub fn lets_in(&self, path: &str, headers: &HeaderMap) -> bool {
        let told = headers
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let mut asked = self.0.lock().expect("door");
        let is_welcome = asked.wanted.is_none() || asked.wanted == told;
        asked.heard.push((path.to_owned(), told));
        is_welcome
    }
}
