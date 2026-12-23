use self::acloud::platform::sql;
use exports::acloud::platform::assistant_tools::{Guest, Outcome, ToolError};

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "wit-tools",
    ],
    world: "vendor:tools/app@1.0.0",
    generate_all,
});

struct Tools;

impl Guest for Tools {
    fn call(name: String, input: String) -> Result<Outcome, ToolError> {
        match name.as_str() {
            "list" => list(),
            "add" | "peek" => add(input),
            "shout" => Ok(said("x".repeat(70 * 1024))),
            _ => Err(ToolError::NotFound),
        }
    }
}

fn said(text: String) -> Outcome {
    Outcome { text, data: None }
}

fn failed(error: sql::Error) -> ToolError {
    match error {
        sql::Error::Denied => ToolError::Denied,
        other => ToolError::Failed(format!("{other:?}")),
    }
}

fn list() -> Result<Outcome, ToolError> {
    let rows = sql::query(include_str!("../sql/list.sql"), &[]).map_err(failed)?;
    let titles: Vec<&str> = rows
        .rows
        .iter()
        .filter_map(|row| match row.first() {
            Some(sql::Value::Text(title)) => Some(title.as_str()),
            _ => None,
        })
        .collect();
    Ok(said(format!("titles:{}", titles.join(","))))
}

fn add(input: String) -> Result<Outcome, ToolError> {
    let title = input.split('"').nth(3).unwrap_or_default().to_owned();
    sql::execute(include_str!("../sql/add.sql"), &[sql::Value::Text(title)]).map_err(failed)?;
    Ok(said("added".to_owned()))
}

export!(Tools);
