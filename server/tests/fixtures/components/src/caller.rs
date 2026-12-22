use exports::acloud::platform::job_handler;

wit_bindgen::generate!({
    path: ["../../../../crates/platform/wit", "wit-worker"],
    world: "vendor:worker/caller@1.0.0",
    generate_all,
});

struct Caller;

impl job_handler::Guest for Caller {
    fn handle(run: job_handler::Run) -> Result<(), String> {
        Err(vendor::worker::vault::look(run.input.trim_matches('"')))
    }
}

export!(Caller);
