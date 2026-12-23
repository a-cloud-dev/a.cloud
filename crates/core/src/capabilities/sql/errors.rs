use crate::capabilities::CapabilityError;

pub(super) fn sql_state(error: &sqlx::Error) -> Option<String> {
    error
        .as_database_error()
        .and_then(|found| found.code())
        .map(|code| code.into_owned())
}

pub(super) fn map(error: sqlx::Error) -> CapabilityError {
    let Some(state) = sql_state(&error) else {
        return match error {
            sqlx::Error::PoolTimedOut => {
                CapabilityError::Limit("no database connection is free".into())
            }
            other => other.into(),
        };
    };
    match state.as_str() {
        "23505" => CapabilityError::Conflict(constraint(&error, "unique")),
        "23503" => CapabilityError::Conflict(constraint(&error, "foreign key")),
        "40001" | "40P01" => CapabilityError::Conflict("concurrent change, try again".into()),
        "57014" => CapabilityError::Limit("the statement ran too long".into()),
        "55P03" => CapabilityError::Limit("a lock was not free in time".into()),
        "25P03" => CapabilityError::Limit("the transaction was idle too long".into()),
        "25006" | "42501" => CapabilityError::Denied,
        "53100" | "53200" | "53300" | "53400" | "54000" => {
            CapabilityError::Limit(format!("database limit (SQLSTATE {state})"))
        }
        code if code.starts_with("22") || code.starts_with("23") => {
            CapabilityError::Invalid(format!("the value was refused (SQLSTATE {state})"))
        }
        code if code.starts_with("42") || code.starts_with("0A") => {
            CapabilityError::Invalid(format!("the statement was refused (SQLSTATE {state})"))
        }
        _ => error.into(),
    }
}

fn constraint(error: &sqlx::Error, kind: &str) -> String {
    let name = error
        .as_database_error()
        .and_then(|found| found.constraint())
        .unwrap_or_default();
    format!("{kind} constraint {name} is violated")
}
