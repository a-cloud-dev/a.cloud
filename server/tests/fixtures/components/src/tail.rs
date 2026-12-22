use std::collections::BTreeMap;

use exports::vendor::chain::tail::Guest;
use wasip2::{clocks::monotonic_clock, random::random};

#[cfg(not(feature = "wrong-shape"))]
wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../crates/api/wit/acloud-http",
        "wit",
    ],
    world: "vendor:chain/end",
    generate_all,
});
#[cfg(feature = "wrong-shape")]
wit_bindgen::generate!({ path: "wit-incompatible", world: "vendor:chain/end" });

struct Tail;

fn exercise_host(input: &str) -> String {
    let started = monotonic_clock::now();
    let entropy = random::get_random_u64();
    let words: BTreeMap<usize, &str> = input.split('-').enumerate().collect();
    let joined: Vec<&str> = words.into_values().collect();
    assert!(
        monotonic_clock::now() >= started,
        "the clock ran backwards after drawing {entropy}"
    );
    joined.join("-")
}

impl Guest for Tail {
    #[cfg(not(any(feature = "upgraded", feature = "wrong-shape")))]
    fn note(input: String) -> String {
        format!("tail:{}", exercise_host(&input))
    }

    #[cfg(feature = "upgraded")]
    fn note(input: String) -> String {
        format!("tail2:{}", exercise_host(&input))
    }

    #[cfg(feature = "wrong-shape")]
    fn note(input: String) -> u32 {
        u32::try_from(exercise_host(&input).len()).unwrap_or(u32::MAX)
    }
}

export!(Tail);
