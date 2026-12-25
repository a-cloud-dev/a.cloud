use exports::plugin::diary::dates::{Failure, Guest};

#[cfg(not(any(feature = "reshaped", feature = "dated", feature = "who")))]
wit_bindgen::generate!({ path: "wit-diary", world: "plugin:diary/diary" });
#[cfg(feature = "reshaped")]
wit_bindgen::generate!({ path: "wit-diary-reshaped", world: "plugin:diary/diary" });

#[cfg(feature = "who")]
wit_bindgen::generate!({
    path: ["../../../../crates/platform/wit", "wit-diary-who"],
    world: "plugin:diary/diary",
    generate_all,
});

#[cfg(feature = "dated")]
wit_bindgen::generate!({
    path: ["wit-dated-platform", "wit-diary-dated"],
    world: "plugin:diary/diary",
    generate_all,
});

#[cfg(all(feature = "dated", not(feature = "reshaped")))]
fn ask_for_a_room(day: &str) {
    use crate::diary::acloud::platform::live;

    let about = live::Subject {
        kind: "day".to_owned(),
        id: day.to_owned(),
    };
    drop(live::read(&about));
}

#[cfg(not(any(feature = "dated", feature = "reshaped", feature = "who")))]
fn ask_for_a_room(_: &str) {}

struct Diary;

impl Guest for Diary {
    #[cfg(feature = "who")]
    fn count(_: String) -> Result<u32, Failure> {
        let caller = crate::diary::acloud::platform::identity::caller()
            .map_err(|_| Failure::Unavailable)?;
        let length = caller.map_or(0, |name| name.len());
        u32::try_from(length * 10).map_err(|_| Failure::Unavailable)
    }

    #[cfg(not(any(feature = "reshaped", feature = "who")))]
    fn count(day: String) -> Result<u32, Failure> {
        ask_for_a_room(&day);
        u32::try_from(day.len()).map_err(|_| Failure::Unavailable)
    }

    #[cfg(feature = "reshaped")]
    fn count(day: String, skipped: u32) -> Result<u32, Failure> {
        u32::try_from(day.len())
            .map(|length| length.saturating_sub(skipped))
            .map_err(|_| Failure::Unavailable)
    }
}

export!(Diary);
