use exports::acloud::http::handler::{AnswerBody, Guest, Header, Request, Response};

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../crates/api/wit/acloud-http",
        "wit-diary",
        "wit-asker",
    ],
    world: "vendor:asker/asker",
    generate_all,
});

struct Asker;

impl Guest for Asker {
    fn handle(_request: Request) -> Response {
        let answer = match plugin::diary::dates::count("today") {
            Ok(count) => format!("diary says {count}"),
            Err(failure) => format!("no diary: {failure:?}"),
        };
        Response {
            status: 200,
            headers: vec![Header {
                name: "content-type".to_owned(),
                value: "text/plain".to_owned(),
            }],
            body: AnswerBody::Bytes(answer.into_bytes()),
        }
    }
}

export!(Asker);
