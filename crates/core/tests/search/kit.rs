use acloud_core::collections::Kind as Collection;
use acloud_core::files::Condition;
use acloud_core::search::{Answer, Hit, Mode, Request};
use acloud_core::secret::unix_now;

pub use crate::common::*;

pub fn request(user: i64, query: &str, mode: Mode) -> Request {
    Request {
        user,
        query: query.to_owned(),
        mode,
        kinds: Vec::new(),
        limit: 50,
        offset: 0,
        after: None,
        before: None,
        within: None,
        now: unix_now(),
    }
}

pub async fn find(w: &World, user: i64, query: &str) -> Answer {
    w.cloud
        .search
        .search(&request(user, query, Mode::Full))
        .await
        .expect("search")
}

pub async fn instant(w: &World, user: i64, query: &str) -> Answer {
    w.cloud
        .search
        .search(&request(user, query, Mode::Instant))
        .await
        .expect("search")
}

pub fn hits(answer: &Answer) -> Vec<&Hit> {
    answer.groups.iter().flat_map(|group| &group.hits).collect()
}

pub fn titles(answer: &Answer) -> Vec<String> {
    hits(answer)
        .iter()
        .map(|hit| {
            hit.title
                .strip_suffix(".md")
                .unwrap_or(&hit.title)
                .to_owned()
        })
        .collect()
}

pub async fn index(w: &World) {
    let report = w.cloud.search.index_now().await.expect("work");
    assert_eq!(report.failed, 0);
}

pub fn event(uid: &str, summary: &str, extra: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20260310T090000Z\r\nDTEND:20260310T100000Z\r\nSUMMARY:{summary}\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

pub fn card(uid: &str, name: &str) -> String {
    format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:{name}\r\nEND:VCARD\r\n")
}

pub async fn put_event(w: &World, owner: i64, uid: &str, summary: &str, extra: &str) {
    w.cloud
        .collections
        .put(
            owner,
            Collection::Calendar,
            "personal",
            &format!("{uid}.ics"),
            &event(uid, summary, extra),
            Condition::None,
        )
        .await
        .expect("event");
}

pub async fn put_card(w: &World, owner: i64, uid: &str, name: &str) {
    w.cloud
        .collections
        .put(
            owner,
            Collection::AddressBook,
            "contacts",
            &format!("{uid}.vcf"),
            &card(uid, name),
            Condition::None,
        )
        .await
        .expect("card");
}

pub async fn page(w: &World, owner: i64, title: &str, text: &str) -> i64 {
    let root = root_id(w, owner).await;
    let written = file(w, owner, root, &format!("{title}.md"), text).await;
    written.node.id
}
