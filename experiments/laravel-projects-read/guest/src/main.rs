wit_bindgen::generate!({ path: "../wit", world: "native-consumer", generate_all });

use acloud::projects_read::lookup::{self, ReadError};

struct Consumer;

impl Guest for Consumer {
    fn summarize(key: String, sample_rounds: u32) -> (u16, String) {
        let issue = lookup::read_issue(&key);
        for round in 0..sample_rounds {
            std::hint::black_box(round);
        }
        match issue {
            Ok(issue) => (
                200,
                serde_json::json!({"key": issue.key, "summary": issue.summary, "resolved": issue.resolved}).to_string(),
            ),
            Err(ReadError::Denied) => (403, String::new()),
            Err(ReadError::NotFound) => (404, String::new()),
        }
    }
}

export!(Consumer);

fn main() {}
