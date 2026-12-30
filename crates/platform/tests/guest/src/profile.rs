use crate::acloud::platform::{directory, profiles};
use crate::failed;

fn asked(people: &[&str]) -> Vec<String> {
    people.iter().map(|id| (*id).to_owned()).collect()
}

fn each<T>(found: Vec<Option<T>>, shown: impl Fn(T) -> String) -> String {
    let shown = found
        .into_iter()
        .map(|one| one.map_or_else(|| "none".to_owned(), &shown));
    shown.collect::<Vec<_>>().join(",")
}

pub(crate) fn profile(step: &[&str]) -> Option<Result<String, String>> {
    let part = |text: &str| Some(text.to_owned()).filter(|text| text != "-");
    Some(match step {
        ["positions", people @ ..] => directory::positions(&asked(people))
            .map(|found| each(found, |one| format!("{}/{}", one.title, one.department)))
            .map_err(errors!(directory)),
        ["changeable", people @ ..] => profiles::allowed(&asked(people))
            .map(|found| each(found, |one| format!("{}/{}", one.title, one.department)))
            .map_err(errors!(profiles)),
        ["position", person, title, department] => {
            let change = profiles::PositionChange {
                title: part(title),
                department: part(department),
            };
            profiles::set_position(person, &change)
                .map(|()| String::new())
                .map_err(errors!(profiles))
        }
        _ => return None,
    })
}
