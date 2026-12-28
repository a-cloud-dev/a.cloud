use std::collections::BTreeMap;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use super::{OPTIONS, words};

pub struct Heading {
    pub start: usize,
    pub level: u8,
    pub text: String,
    pub id: String,
}

pub fn headings(text: &str) -> Vec<Heading> {
    let mut taken = BTreeMap::new();
    let mut open: Option<(usize, u8, Vec<Event<'_>>)> = None;
    let mut found = Vec::new();
    for (event, range) in Parser::new_ext(text, OPTIONS).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                open = Some((range.start, level as u8, Vec::new()));
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((start, level, inside)) = open.take() {
                    let text = words(&inside);
                    let id = unused(&anchor(&text), &mut taken);
                    found.push(Heading {
                        start,
                        level,
                        text,
                        id,
                    });
                }
            }
            other => {
                if let Some((_, _, inside)) = open.as_mut() {
                    inside.push(other);
                }
            }
        }
    }
    found
}

fn anchor(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|one| one.is_alphanumeric() || matches!(one, ' ' | '-' | '_'))
        .map(|one| if one == ' ' { '-' } else { one })
        .collect()
}

fn unused(id: &str, taken: &mut BTreeMap<String, usize>) -> String {
    let times = taken.entry(id.to_owned()).or_default();
    let free = if *times == 0 {
        id.to_owned()
    } else {
        format!("{id}-{times}")
    };
    *times += 1;
    free
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_are_those_of_the_forge() {
        let text = "# A, `b` c\n\n```sh\n# no heading\n```\n\n## Same\n\n## Same\n";
        let found = headings(text);
        let ids: Vec<&str> = found.iter().map(|one| one.id.as_str()).collect();

        assert_eq!(ids, ["a-b-c", "same", "same-1"]);
        assert_eq!(&text[found[1].start..found[1].start + 7], "## Same");
    }
}
