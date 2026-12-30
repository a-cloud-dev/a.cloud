use self::acloud::platform::profiles::{self, Error, PositionChange};
use exports::acloud::http::handler::{self as http, AnswerBody, Request, Response};
use exports::acloud::page::handler::{self as page, Answer, Visit};
use exports::acloud::platform::assistant_tools::{self as tools, Outcome, ToolError};

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../crates/api/wit/acloud-http",
        "../../../../docs/platform-2/interfaces/page.wit",
        "wit-chart",
    ],
    world: "vendor:chart/app@1.0.0",
    generate_all,
});

struct Chart;

fn promote(path: &str) -> String {
    let (person, title) = path.trim_matches('/').split_once('/').unwrap_or_default();
    let change = PositionChange {
        title: Some(title.to_owned()),
        department: None,
    };
    match profiles::set_position(person, &change) {
        Ok(()) => "promoted".to_owned(),
        Err(Error::Denied) => "denied".to_owned(),
        Err(other) => format!("{other:?}"),
    }
}

impl http::Guest for Chart {
    fn handle(request: Request) -> Response {
        Response {
            status: 200,
            headers: Vec::new(),
            body: AnswerBody::Bytes(promote(&request.path).into_bytes()),
        }
    }
}

impl page::Guest for Chart {
    fn handle(visit: Visit) -> Answer {
        Answer::Data(format!("{:?}", promote(&visit.path)))
    }
}

impl tools::Guest for Chart {
    fn call(_: String, input: String) -> Result<Outcome, ToolError> {
        let path = input.split('"').nth(3).unwrap_or_default();
        Ok(Outcome {
            text: promote(path),
            data: None,
        })
    }
}

export!(Chart);
