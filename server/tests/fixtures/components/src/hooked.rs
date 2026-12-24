use self::acloud::platform::webhooks;
use exports::acloud::platform::job_handler::{Guest as Jobs, Run};
use exports::acloud::platform::webhook_handler::{Delivery, Guest as Told};

wit_bindgen::generate!({
    path: ["../../../../crates/platform/wit", "wit-worker"],
    world: "vendor:worker/hooked@1.0.0",
    generate_all,
});

const SECRET: &str = "test-only-hook-secret";

struct Hooked;

fn opened(about: &str) -> Result<String, String> {
    let failed = |error| format!("{error:?}");
    let hook = webhooks::open("git", about).map_err(failed)?;
    webhooks::set_secret("git", about, SECRET).map_err(failed)?;
    Ok(hook.url)
}

impl Jobs for Hooked {
    fn handle(run: Run) -> Result<(), String> {
        match run.input.trim_matches('"').split_once(' ') {
            Some(("open", about)) => Err(opened(about)?),
            Some(("secret", about)) => {
                webhooks::set_secret("git", about, "test-only-next-secret")
                    .map_err(|error| format!("{error:?}"))
            }
            Some(("close", about)) => {
                webhooks::close("git", about).map_err(|error| format!("{error:?}"))
            }
            _ => Err("unknown".to_owned()),
        }
    }
}

impl Told for Hooked {
    fn handle(delivery: Delivery) -> Result<(), String> {
        let body = String::from_utf8_lossy(&delivery.body);
        Err(format!("told {} {body}", delivery.about))
    }
}

export!(Hooked);
