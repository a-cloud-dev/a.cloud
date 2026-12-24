use exports::plugin::diary::dates::{Failure, Guest};

#[cfg(not(feature = "reshaped"))]
wit_bindgen::generate!({ path: "wit-diary", world: "plugin:diary/diary" });
#[cfg(feature = "reshaped")]
wit_bindgen::generate!({ path: "wit-diary-reshaped", world: "plugin:diary/diary" });

struct Diary;

impl Guest for Diary {
    #[cfg(not(feature = "reshaped"))]
    fn count(day: String) -> Result<u32, Failure> {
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
