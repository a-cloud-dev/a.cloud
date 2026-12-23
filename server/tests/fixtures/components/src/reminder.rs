use exports::acloud::platform::alarm_handler::{Alarm, Guest};

wit_bindgen::generate!({
    path: ["../../../../crates/platform/wit", "wit-worker"],
    world: "vendor:worker/reminder@1.0.0",
    generate_all,
});

struct Reminder;

impl Guest for Reminder {
    fn handle(_: Alarm) -> Result<(), String> {
        Ok(())
    }
}

export!(Reminder);
