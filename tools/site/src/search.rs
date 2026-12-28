use serde::Serialize;

use crate::apps::App;
use crate::docs::Page;
use crate::error::{Error, Result};

const LONGEST_TEXT: usize = 700;

#[derive(Serialize)]
struct Entry<'a> {
    k: &'a str,
    p: &'a str,
    h: &'a str,
    u: String,
    x: String,
}

pub fn index(pages: &[Page], apps: &[App]) -> Result<String> {
    let docs = pages.iter().flat_map(|page| {
        page.found
            .iter()
            .enumerate()
            .filter(|(at, found)| *at == 0 || !found.title.is_empty())
            .map(|(_, found)| Entry {
                k: &page.part,
                p: &page.title,
                h: &found.title,
                u: match found.id.as_str() {
                    "" => page.url.clone(),
                    id => format!("{}#{id}", page.url),
                },
                x: cut(&found.text),
            })
    });
    let apps = apps.iter().map(|app| Entry {
        k: "apps",
        p: &app.name,
        h: "",
        u: app.url.clone(),
        x: app.summary.clone(),
    });
    let all: Vec<Entry<'_>> = apps.chain(docs).collect();
    serde_json::to_string(&all).map_err(|cause| Error::about("the search index", cause))
}

fn cut(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().take(LONGEST_TEXT).collect()
}
