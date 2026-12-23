use exports::acloud::platform::assistant_tools::{Guest, Outcome, ToolError};
use vendor::jot::keeper;

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "wit-jot",
    ],
    world: "vendor:jot/relay@1.0.0",
    generate_all,
});

struct Relay;

impl Guest for Relay {
    fn call(name: String, _input: String) -> Result<Outcome, ToolError> {
        let text = match name.as_str() {
            "read_through" => keeper::jot("by reading"),
            "write_through" => keeper::jot("by writing"),
            "titles" => keeper::titles(),
            _ => return Err(ToolError::NotFound),
        };
        Ok(Outcome { text, data: None })
    }
}

export!(Relay);
