use crate::acloud::platform::{farewells, identity};
use crate::{failed, shown_share};

fn receiver(event: &str) -> Result<String, String> {
    farewells::given_to(event)
        .map(|found| match found {
            farewells::Receiver::Person(id) => format!("person {id}"),
            farewells::Receiver::TeamFolder(id) => format!("team folder {id}"),
            farewells::Receiver::Nobody => "nobody".to_owned(),
        })
        .map_err(errors!(farewells))
}

fn things(event: &str, after: &str, limit: &str) -> Result<String, String> {
    let after = Some(after).filter(|after| !after.is_empty());
    let page = farewells::things(event, after, limit.parse().unwrap_or_default())
        .map_err(errors!(farewells))?;
    let shown = page.things.iter().map(|thing| {
        let owned = if thing.is_owned { "owned" } else { "shared" };
        let shares: Vec<String> = thing
            .shares
            .iter()
            .filter_map(|share| {
                shown_share(share)
                    .split_once('|')
                    .map(|(_, to)| to.to_owned())
            })
            .collect();
        format!("{} {} {owned} [{}]", thing.kind, thing.id, shares.join(","))
    });
    let shown: Vec<String> = shown.collect();
    let more = if page.next.is_some() { " more" } else { "" };
    Ok(format!("{}{more}", shown.join(";")))
}

fn standing(ids: &[&str]) -> Result<String, String> {
    let ids: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
    identity::standing_of(&ids)
        .map(|found| {
            let words = found.iter().map(|one| match one {
                identity::Standing::Active => "active",
                identity::Standing::Away => "away",
                identity::Standing::Gone => "gone",
                identity::Standing::Unknown => "unknown",
            });
            words.collect::<Vec<_>>().join(",")
        })
        .map_err(errors!(identity))
}

fn left(name: &str, size: &str) -> farewells::Left {
    farewells::Left {
        name: name.to_owned(),
        size: size.parse().ok(),
    }
}

pub(crate) fn step(step: &[&str]) -> Option<Result<String, String>> {
    let done = |()| String::new();
    Some(match step {
        ["receiver", event] => receiver(event),
        ["things", event, after, limit] => things(event, after, limit),
        ["hand-over", event, kind, id, person] => farewells::hand_over(event, kind, id, person)
            .map(done)
            .map_err(errors!(farewells)),
        ["let-go", event, kind, id] => farewells::unregister(event, kind, id)
            .map(done)
            .map_err(errors!(farewells)),
        ["leave", event, kind, id, name, size] => {
            farewells::leave(event, kind, id, &left(name, size))
                .map(done)
                .map_err(errors!(farewells))
        }
        ["leave-later", kind, id, name, size] => {
            farewells::leave_later(kind, id, &left(name, size))
                .map(done)
                .map_err(errors!(farewells))
        }
        ["new-owner", event] => farewells::new_owner(event)
            .map(|found| found.unwrap_or_else(|| "nobody".to_owned()))
            .map_err(errors!(farewells)),
        ["settled", event] => farewells::settled(event)
            .map(done)
            .map_err(errors!(farewells)),
        ["standing", ids @ ..] => standing(ids),
        _ => return None,
    })
}
