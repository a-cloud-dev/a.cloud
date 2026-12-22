use exports::vendor::chain::middle::Guest;

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../crates/api/wit/acloud-http",
        "wit",
    ],
    world: "vendor:chain/relay",
    generate_all,
});

struct Middle;

impl Guest for Middle {
    fn label(input: String) -> String {
        format!("middle>{}", vendor::chain::tail::note(&input))
    }
}

export!(Middle);
