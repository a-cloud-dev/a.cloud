use acloud_api::{
    SearchAnswer, SearchChip, SearchDateCount, SearchFacets, SearchGroup, SearchHit, SearchKind,
    SearchKindCount, SearchPersonCount, SearchSnippet,
};
use acloud_core::search::operators::Chip;
use acloud_core::search::{Answer, Group, Hit, Kind, Target};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

pub const fn kind(kind: Kind) -> SearchKind {
    match kind {
        Kind::File => SearchKind::File,
        Kind::Wiki => SearchKind::Wiki,
        Kind::Issue => SearchKind::Issue,
        Kind::Mail => SearchKind::Mail,
        Kind::Chat => SearchKind::Chat,
        Kind::Event => SearchKind::Event,
        Kind::Contact => SearchKind::Contact,
        Kind::Person => SearchKind::Person,
        Kind::Plugin => SearchKind::Plugin,
    }
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn open(hit: &Hit) -> String {
    let title = utf8_percent_encode(&hit.title, NON_ALPHANUMERIC);
    match (&hit.target, hit.kind) {
        (Target::File { folder: true, .. }, _) => format!("/files/folders/{}", hit.id),
        (Target::File { .. }, _)
            if acloud_api::OfficeKind::of_name(&hit.title)
                .is_some_and(|kind| crate::support::office::ENABLED.contains(&kind)) =>
        {
            format!("/office/{}", hit.id)
        }
        (
            Target::File {
                parent: Some(parent),
                ..
            },
            _,
        ) => {
            format!("/files/folders/{parent}?select={}", hit.id)
        }
        (Target::File { .. }, _) => format!("/files/search?q={title}"),
        (Target::Issue { project_key, key }, _) => format!("/projects/{project_key}/issues/{key}"),
        (
            Target::Mail {
                mailbox, thread, ..
            },
            _,
        ) => format!("/mail/folders/{mailbox}?thread={thread}"),
        (Target::Chat { .. }, _) | (_, Kind::Chat) => format!("/chat/hit/{}", hit.id),
        (_, Kind::Wiki) => format!("/wiki/pages/{}", hit.id),
        (_, Kind::Event) => "/calendar".to_owned(),
        (_, Kind::Contact | Kind::Person) => format!("/contacts?q={title}"),
        (_, Kind::Plugin) => hit.path.clone(),
        (_, Kind::Mail) => format!("/mail/search?q={title}"),
        (_, Kind::File | Kind::Issue) => "/home".to_owned(),
    }
}

fn container(hit: &Hit) -> Option<String> {
    match &hit.target {
        Target::Mail { mailbox_name, .. } => Some(mailbox_name.clone()),
        Target::Chat { room_name, .. } => room_name.clone(),
        _ => None,
    }
}

fn hit(found: &Hit) -> SearchHit {
    SearchHit {
        kind: kind(found.kind),
        id: found.id,
        title: found.title.clone(),
        path: found.path.clone(),
        snippet: found.snippet.as_ref().map(|snippet| SearchSnippet {
            text: snippet.text.clone(),
            marks: snippet
                .marks
                .iter()
                .map(|(from, to)| (count(*from), count(*to)))
                .collect(),
        }),
        author_id: found.author_id,
        author_name: found.author_name.clone(),
        modified_at: found.modified_at,
        score: found.score,
        open: open(found),
        container: container(found),
    }
}

fn group(found: &Group) -> SearchGroup {
    SearchGroup {
        kind: kind(found.kind),
        hits: found.hits.iter().map(hit).collect(),
        total: count(found.total),
        approximate: found.approximate,
    }
}

fn chip(found: &Chip) -> SearchChip {
    SearchChip {
        operator: found.operator.clone(),
        value: found.value.clone(),
    }
}

pub fn answer(found: &Answer, cursor: impl Fn(usize) -> String) -> SearchAnswer {
    SearchAnswer {
        files: Vec::new(),
        people: Vec::new(),
        events: Vec::new(),
        pages: Vec::new(),
        late: found.late.iter().map(|k| k.name().to_owned()).collect(),
        groups: found.groups.iter().map(group).collect(),
        facets: SearchFacets {
            kinds: found
                .facets
                .kinds
                .iter()
                .map(|entry| SearchKindCount {
                    kind: kind(entry.kind),
                    count: count(entry.count),
                })
                .collect(),
            people: found
                .facets
                .people
                .iter()
                .map(|entry| SearchPersonCount {
                    id: entry.id,
                    name: entry.name.clone(),
                    count: count(entry.count),
                })
                .collect(),
            dates: found
                .facets
                .dates
                .iter()
                .map(|entry| SearchDateCount {
                    label: entry.label.clone(),
                    count: count(entry.count),
                })
                .collect(),
        },
        parsed: found.parsed.iter().map(chip).collect(),
        semantic: found.semantic,
        reranked: found.reranked,
        took_ms: found.took_ms,
        next_cursor: found.next_offset.map(cursor),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(kind: Kind, title: &str) -> Hit {
        Hit {
            kind,
            id: 7,
            title: title.to_owned(),
            path: String::new(),
            snippet: None,
            author_id: None,
            author_name: None,
            modified_at: 0,
            score: 0.0,
            target: Target::None,
        }
    }

    #[test]
    fn people_mail_and_chat_open_in_their_own_app() {
        assert_eq!(
            open(&found(Kind::Person, "Anna Weber")),
            "/contacts?q=Anna%20Weber"
        );
        assert_eq!(open(&found(Kind::Contact, "Anna")), "/contacts?q=Anna");
        assert_eq!(open(&found(Kind::Mail, "Offer")), "/mail/search?q=Offer");
        assert_eq!(open(&found(Kind::Chat, "hi")), "/chat/hit/7");
    }
}
