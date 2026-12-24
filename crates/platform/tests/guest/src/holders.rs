use crate::acloud::platform::authorization;
use crate::failed;

pub fn of(kind: &str, id: &str, action: &str, after: &str, limit: &str) -> Result<String, String> {
    let given = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    let limit = limit.parse().unwrap_or(0);
    let page = authorization::people(
        kind,
        id,
        given(action).as_deref(),
        given(after).as_deref(),
        limit,
    )
    .map_err(errors!(authorization))?;
    let people: Vec<String> = page
        .people
        .iter()
        .map(|found| format!("{}={}", found.person, found.actions.join(",")))
        .collect();
    Ok(format!(
        "{}|{}",
        people.join(";"),
        page.next.unwrap_or_default()
    ))
}
