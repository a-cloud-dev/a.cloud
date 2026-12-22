use crate::acloud::platform::secrets;
use crate::failed;

pub(crate) fn secrets_step(step: &[&str]) -> Option<Result<String, String>> {
    let done = |()| String::new();
    Some(match step {
        ["secret-set", name, value, host] => secrets::set(name, value, host)
            .map(done)
            .map_err(errors!(secrets)),
        ["secret-is-set", name] => secrets::is_set(name)
            .map(|found| found.to_string())
            .map_err(errors!(secrets)),
        ["secret-remove", name] => secrets::remove(name)
            .map(done)
            .map_err(errors!(secrets)),
        _ => return None,
    })
}
