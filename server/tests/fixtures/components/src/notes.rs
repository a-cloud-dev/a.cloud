use self::acloud::platform::{authorization, config, identity, log, sql, transactions};
use exports::acloud::platform::job_handler;
use exports::acloud::http::handler::{
    AnswerBody, Content, Guest, Header, Method, Request, Response,
};

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../crates/api/wit/acloud-http",
        "wit-notes",
    ],
    world: "vendor:notes/app@1.0.0",
    generate_all,
});

struct Notes;

impl Guest for Notes {
    fn handle(request: Request) -> Response {
        let outcome = match (request.method, request.path.as_str()) {
            (Method::Get, "/whoami") => whoami(),
            (Method::Post, "/notes") => add(&text(&request.body)),
            (Method::Get, "/notes") => list(),
            (Method::Get, "/check") => check(&request.query),
            _ => Err((404, String::new())),
        };
        match outcome {
            Ok(body) => response(200, body),
            Err((status, body)) => response(status, body),
        }
    }
}

impl job_handler::Guest for Notes {
    fn handle(run: job_handler::Run) -> Result<(), String> {
        let title = [sql::Value::Text(run.input)];
        sql::execute(include_str!("../sql/add.sql"), &title)
            .map(drop)
            .map_err(|error| format!("{error:?}"))
    }
}

type Outcome = Result<String, (u16, String)>;

macro_rules! errors {
    ($module:ident) => {
        |error| match error {
            $module::Error::Denied => (403, "denied".to_owned()),
            $module::Error::NotFound => (404, "not found".to_owned()),
            $module::Error::Invalid(reason) => (422, reason),
            $module::Error::Conflict(reason) => (409, reason),
            $module::Error::Limit(reason) => (429, reason),
            $module::Error::Unavailable => (503, "unavailable".to_owned()),
        }
    };
}

fn text(body: &Content) -> String {
    match body {
        Content::Bytes(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        Content::Blob(_) => String::new(),
    }
}

fn whoami() -> Outcome {
    let actor = identity::current().map_err(errors!(identity))?;
    Ok(actor.display_name)
}

fn add(title: &str) -> Outcome {
    transactions::begin().map_err(errors!(transactions))?;
    let rows = sql::query(
        include_str!("../sql/add.sql"),
        &[sql::Value::Text(title.to_owned())],
    )
    .map_err(errors!(sql))?;
    transactions::commit().map_err(errors!(transactions))?;
    let Some([sql::Value::Int64(id)]) = rows.rows.first().map(Vec::as_slice) else {
        return Err((500, "no id".to_owned()));
    };
    let id = id.to_string();
    authorization::register("note", &id).map_err(errors!(authorization))?;
    log::write(log::Level::Info, "a note was added", &[]).map_err(errors!(log))?;
    Ok(id)
}

fn list() -> Outcome {
    let greeting = match config::get("greeting").map_err(errors!(config))? {
        Some(config::Value::Text(text)) => text,
        _ => String::new(),
    };
    let rows = sql::query(include_str!("../sql/list.sql"), &[]).map_err(errors!(sql))?;
    let titles: Vec<&str> = rows
        .rows
        .iter()
        .filter_map(|row| match row.first() {
            Some(sql::Value::Text(title)) => Some(title.as_str()),
            _ => None,
        })
        .collect();
    Ok(format!("{greeting}:{}", titles.join(",")))
}

fn check(id: &str) -> Outcome {
    let target = authorization::ResourceRef {
        owner: "notes".to_owned(),
        kind: "note".to_owned(),
        id: id.to_owned(),
    };
    let held = authorization::check(&target, "edit").map_err(errors!(authorization))?;
    Ok(held.to_string())
}

fn response(status: u16, body: String) -> Response {
    Response {
        status,
        headers: vec![Header {
            name: "content-type".to_owned(),
            value: "text/plain".to_owned(),
        }],
        body: AnswerBody::Bytes(body.into_bytes()),
    }
}

export!(Notes);
