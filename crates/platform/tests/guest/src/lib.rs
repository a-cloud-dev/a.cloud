wit_bindgen::generate!({
    path: ["../../wit", "../../../api/wit/acloud-serve", "wit"],
    world: "zz:probe/fixture@1.0.0",
    generate_all,
});

use self::acloud::platform::{
    authorization, config, events, identity, jobs, log, notifications, peers, sql, transactions,
    types,
};
use self::exports::acloud::platform::{event_handler, job_handler};
use self::services::{finding, named, people, storing};
use self::sharing::{listing, sharing, shown_share};

struct Probe;

export!(Probe);

fn failed(case: &str, message: &str) -> String {
    format!("err:{case}:{message}")
}

macro_rules! errors {
    ($module:ident) => {
        |error| match error {
            $module::Error::Denied => failed("denied", ""),
            $module::Error::NotFound => failed("not-found", ""),
            $module::Error::Invalid(message) => failed("invalid", &message),
            $module::Error::Conflict(message) => failed("conflict", &message),
            $module::Error::Limit(message) => failed("limit", &message),
            $module::Error::Unavailable => failed("unavailable", ""),
        }
    };
}

mod brought;
mod drive;
mod farewell;
mod holders;
mod measured;
mod outgoing;
mod profile;
mod remote;
mod services;
mod sharing;

fn answered(outcome: Result<String, String>) -> String {
    match outcome {
        Ok(value) => format!("ok:{value}"),
        Err(error) => error,
    }
}

fn parameter(text: &str) -> sql::Value {
    match text.split_once(':') {
        Some(("i", number)) => sql::Value::Int64(number.parse().unwrap_or_default()),
        Some(("t", text)) => sql::Value::Text(text.to_owned()),
        Some(("u", text)) => sql::Value::Uuid(text.to_owned()),
        Some(("j", text)) => sql::Value::Json(text.to_owned()),
        _ => sql::Value::Null(sql::ColumnType::Text),
    }
}

fn shown(value: &sql::Value) -> String {
    match value {
        sql::Value::Null(_) => "null".to_owned(),
        sql::Value::Boolean(flag) => flag.to_string(),
        sql::Value::Int32(number) | sql::Value::Date(number) => number.to_string(),
        sql::Value::Int64(number) | sql::Value::Timestamp(number) => number.to_string(),
        sql::Value::Double(number) => number.to_string(),
        sql::Value::Text(text)
        | sql::Value::Uuid(text)
        | sql::Value::Json(text)
        | sql::Value::Numeric(text) => text.clone(),
        sql::Value::Bytes(bytes) => format!("{bytes:?}"),
    }
}

fn query(statement: &str, parameters: &[String]) -> Result<String, String> {
    let values: Vec<sql::Value> = parameters.iter().map(|text| parameter(text)).collect();
    let rows = sql::query(statement, &values).map_err(errors!(sql))?;
    let lines: Vec<String> = rows
        .rows
        .iter()
        .map(|row| row.iter().map(shown).collect::<Vec<_>>().join("|"))
        .collect();
    Ok(lines.join(";"))
}

fn database(step: &[&str], all: &[String]) -> Option<Result<String, String>> {
    let done = |()| String::new();
    Some(match step {
        ["q", statement, ..] => query(statement, &all[2..]),
        ["x", statement, ..] => {
            let values: Vec<sql::Value> = all[2..].iter().map(|text| parameter(text)).collect();
            sql::execute(statement, &values)
                .map(|affected| affected.to_string())
                .map_err(errors!(sql))
        }
        ["begin"] => transactions::begin()
            .map(done)
            .map_err(errors!(transactions)),
        ["commit"] => transactions::commit()
            .map(done)
            .map_err(errors!(transactions)),
        ["rollback"] => transactions::rollback()
            .map(done)
            .map_err(errors!(transactions)),
        ["savepoint"] => transactions::savepoint()
            .map(done)
            .map_err(errors!(transactions)),
        ["release"] => transactions::release_savepoint()
            .map(done)
            .map_err(errors!(transactions)),
        ["back"] => transactions::rollback_to_savepoint()
            .map(done)
            .map_err(errors!(transactions)),
        _ => return None,
    })
}

fn work(step: &[&str]) -> Option<Result<String, String>> {
    let done = |()| String::new();
    Some(match step {
        ["publish", name, kind, id] => events::publish(
            name,
            &types::Subject {
                kind: (*kind).to_owned(),
                id: (*id).to_owned(),
            },
        )
        .map(done)
        .map_err(errors!(events)),
        ["enqueue", name, input, key, run_at] => jobs::enqueue(&jobs::Job {
            name: (*name).to_owned(),
            input: (*input).to_owned(),
            run_at: run_at.parse().ok(),
            key: Some((*key).to_owned()).filter(|key| !key.is_empty()),
        })
        .map(done)
        .map_err(errors!(jobs)),
        ["cancel", name, key] => jobs::cancel(name, key)
            .map(|found| found.to_string())
            .map_err(errors!(jobs)),
        _ => return None,
    })
}

fn subject(kind: &str, id: &str) -> types::Subject {
    types::Subject {
        kind: kind.to_owned(),
        id: id.to_owned(),
    }
}

fn notify(kind: &str, page: &str, key: &str, people: &[&str]) -> Result<String, String> {
    let people: Vec<String> = people.iter().map(|id| (*id).to_owned()).collect();
    let about = if page.is_empty() {
        Vec::new()
    } else {
        page.split('+').map(named).collect()
    };
    let sent = notifications::Notification {
        kind: kind.to_owned(),
        about,
        path: format!("/pages/{page}"),
        arguments: vec![("title".to_owned(), page.to_uppercase())],
        key: Some(key.to_owned()).filter(|key| !key.is_empty()),
    };
    notifications::send(&people, &sent)
        .map(|count| count.to_string())
        .map_err(errors!(notifications))
}

fn telling(step: &[&str]) -> Option<Result<String, String>> {
    Some(match step {
        ["notify", kind, page, key, people @ ..] => notify(kind, page, key, people),
        ["withdraw", page] => notifications::withdraw(&subject("page", page))
            .map(|()| String::new())
            .map_err(errors!(notifications)),
        _ => return None,
    })
}

impl event_handler::Guest for Probe {
    fn handle(event: event_handler::Event) -> Result<(), String> {
        match event.subject.id.as_str() {
            "fail" => Err("asked to fail".to_owned()),
            _ => Ok(()),
        }
    }
}

impl job_handler::Guest for Probe {
    fn handle(run: job_handler::Run) -> Result<(), String> {
        match run.input.split_once('/') {
            Some(("report", person)) => {
                let steps: [&[&str]; 4] = [
                    &["whoami"],
                    &["allowed", "page", "p1", "read", person],
                    &["grant", "page", "p1", person, "read"],
                    &["accessible", "page", "read", "", "10"],
                ];
                Err(steps
                    .iter()
                    .map(|step| {
                        answered(
                            listing(step)
                                .or_else(|| sharing(step))
                                .unwrap_or_else(|| other(step)),
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" "))
            }
            _ => Ok(()),
        }
    }
}

fn other(step: &[&str]) -> Result<String, String> {
    match step {
        ["whoami"] => identity::current()
            .map(|actor| format!("{}|{}", actor.id, actor.display_name))
            .map_err(errors!(identity)),
        ["account"] => identity::current()
            .map(|actor| actor.account.unwrap_or_default())
            .map_err(errors!(identity)),
        ["language"] => identity::current()
            .map(|actor| actor.language.unwrap_or_default())
            .map_err(errors!(identity)),
        ["lookup", ids @ ..] => {
            let ids: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
            identity::lookup(&ids)
                .map(|people| {
                    let names = people.iter().map(|person| person.display_name.as_str());
                    names.collect::<Vec<_>>().join(",")
                })
                .map_err(errors!(identity))
        }
        ["get", name] => config::get(name)
            .map(|found| match found {
                Some(config::Value::Text(text)) => text,
                Some(config::Value::Integer(number)) => number.to_string(),
                Some(config::Value::Boolean(flag)) => flag.to_string(),
                None => "none".to_owned(),
            })
            .map_err(errors!(config)),
        ["address"] => config::address().map_err(errors!(config)),
        ["installed", plugin] => peers::is_installed(plugin)
            .map(|found| found.to_string())
            .map_err(errors!(peers)),
        ["log", message] => log::write(log::Level::Info, message, &[])
            .map(|()| String::new())
            .map_err(errors!(log)),
        _ => Err(failed("unknown", "")),
    }
}

impl exports::zz::probe::probe::Guest for Probe {
    fn run(steps: Vec<Vec<String>>) -> Vec<String> {
        steps
            .iter()
            .map(|all| {
                let step: Vec<&str> = all.iter().map(String::as_str).collect();
                match step.as_slice() {
                    ["trap"] => std::process::abort(),
                    ["spin"] => loop {
                        std::hint::black_box(0);
                    },
                    _ => answered(
                        database(&step, all)
                            .or_else(|| sharing(&step))
                            .or_else(|| listing(&step))
                            .or_else(|| work(&step))
                            .or_else(|| telling(&step))
                            .or_else(|| people(&step))
                            .or_else(|| finding(&step))
                            .or_else(|| storing(&step))
                            .or_else(|| outgoing::sending(&step))
                            .or_else(|| remote::secrets_step(&step))
                            .or_else(|| remote::http_step(&step))
                            .or_else(|| drive::drive(&step))
                            .or_else(|| farewell::step(&step))
                            .or_else(|| brought::brought(&step))
                            .or_else(|| profile::profile(&step))
                            .unwrap_or_else(|| other(&step)),
                    ),
                }
            })
            .collect()
    }
}
