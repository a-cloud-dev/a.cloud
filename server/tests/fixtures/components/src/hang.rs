use std::hint::black_box;

use exports::acloud::platform::{event_handler, job_handler};

wit_bindgen::generate!({
    path: ["../../../../crates/platform/wit", "wit-worker"],
    world: "vendor:worker/idle@1.0.0",
    generate_all,
});

struct Idle;

impl event_handler::Guest for Idle {
    fn handle(event: event_handler::Event) -> Result<(), String> {
        Err(format!("heard {} from {}", event.name, event.source))
    }
}

impl job_handler::Guest for Idle {
    fn handle(_: job_handler::Run) -> Result<(), String> {
        loop {
            black_box(0);
        }
    }
}

export!(Idle);
