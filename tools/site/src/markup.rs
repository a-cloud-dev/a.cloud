mod grid;
mod headings;

use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd, html};
use serde::Serialize;

use crate::code::coloured;
use crate::error::{Error, Result};
pub use headings::{Heading, headings};

const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_GFM);
const DEEPEST_IN_CONTENTS: u8 = 3;
const DEEPEST: u8 = 6;

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub struct Piece<'a> {
    pub text: &'a str,
    pub headings: &'a [Heading],
    pub up: u8,
    pub is_first_title: bool,
}

#[derive(Serialize)]
pub struct Mark {
    pub level: u8,
    pub id: String,
    pub text: String,
}

#[derive(Default)]
pub struct Found {
    pub id: String,
    pub title: String,
    pub text: String,
}

pub trait Rules {
    fn link(&mut self, to: &str) -> Result<String>;
    fn picture(&mut self, from: &str, alt: &str) -> Result<String>;
    fn beside(&mut self, heading: &str) -> Result<String>;
}

pub struct Page {
    pub html: String,
    pub marks: Vec<Mark>,
    pub found: Vec<Found>,
}

pub fn page(pieces: &[Piece<'_>], rules: &mut dyn Rules) -> Result<Page> {
    let mut writer = Writer {
        rules,
        html: String::new(),
        marks: Vec::new(),
        found: vec![Found::default()],
    };
    for piece in pieces {
        writer.piece(piece)?;
    }
    Ok(Page {
        html: writer.html,
        marks: writer.marks,
        found: writer.found,
    })
}

struct Writer<'r> {
    rules: &'r mut dyn Rules,
    html: String,
    marks: Vec<Mark>,
    found: Vec<Found>,
}

type Events<'a> = std::vec::IntoIter<Event<'a>>;

fn until<'a>(events: &mut Events<'a>, end: TagEnd) -> Vec<Event<'a>> {
    let mut depth = 0_usize;
    events
        .take_while(|event| {
            match event {
                Event::Start(tag) if tag.to_end() == end => depth += 1,
                Event::End(tag) if *tag == end && depth == 0 => return false,
                Event::End(tag) if *tag == end => depth -= 1,
                _ => {}
            }
            true
        })
        .collect()
}

fn words(events: &[Event<'_>]) -> String {
    let said = events.iter().filter_map(|event| match event {
        Event::Text(text) | Event::Code(text) => Some(text.as_ref()),
        Event::SoftBreak | Event::HardBreak | Event::End(TagEnd::TableCell) => Some(" "),
        _ => None,
    });
    said.collect()
}

impl Writer<'_> {
    fn piece(&mut self, piece: &Piece<'_>) -> Result<()> {
        let mut events = Parser::new_ext(piece.text, OPTIONS)
            .collect::<Vec<_>>()
            .into_iter();
        let mut known = piece.headings.iter();
        let mut drops = piece.is_first_title;
        let mut shown = Vec::new();
        while let Some(event) = events.next() {
            let Event::Start(Tag::Heading { .. }) = event else {
                self.block(event, &mut events, &mut shown)?;
                continue;
            };
            let heading = known
                .next()
                .ok_or_else(|| Error::new("a heading was not counted"))?;
            let inside = until(&mut events, TagEnd::Heading(level_of(heading.level)));
            if std::mem::take(&mut drops) {
                shown.push(raw(self.rules.beside(&heading.text)?));
                continue;
            }
            self.heading(heading, piece.up, inside, &mut shown)?;
        }
        html::push_html(&mut self.html, shown.into_iter());
        Ok(())
    }

    fn heading<'a>(
        &mut self,
        heading: &Heading,
        up: u8,
        inside: Vec<Event<'a>>,
        shown: &mut Vec<Event<'a>>,
    ) -> Result<()> {
        let level = heading.level.saturating_sub(up).clamp(2, DEEPEST);
        let id = &heading.id;
        if level <= DEEPEST_IN_CONTENTS {
            self.marks.push(Mark {
                level,
                id: id.clone(),
                text: heading.text.clone(),
            });
        }
        self.found.push(Found {
            id: id.clone(),
            title: heading.text.clone(),
            text: String::new(),
        });
        shown.push(raw(format!("<h{level} id=\"{id}\">")));
        self.blocks(inside, shown)?;
        if let Some(found) = self.found.last_mut() {
            found.text.clear();
        }
        let about = escape(&heading.text);
        shown.push(raw(format!(
            "<a class=\"anchor\" href=\"#{id}\" aria-label=\"Link to “{about}”\">#</a></h{level}>\n"
        )));
        shown.push(raw(self.rules.beside(&heading.text)?));
        Ok(())
    }

    fn blocks<'a>(&mut self, inside: Vec<Event<'a>>, shown: &mut Vec<Event<'a>>) -> Result<()> {
        let mut events = inside.into_iter();
        while let Some(event) = events.next() {
            self.block(event, &mut events, shown)?;
        }
        Ok(())
    }

    fn block<'a>(
        &mut self,
        event: Event<'a>,
        events: &mut Events<'a>,
        shown: &mut Vec<Event<'a>>,
    ) -> Result<()> {
        match event {
            Event::Start(Tag::Table(_)) => {
                let inside = until(events, TagEnd::Table);
                self.table(inside, shown)?;
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let text = words(&until(events, TagEnd::CodeBlock));
                shown.push(raw(figure(&kind, &text)));
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                let alt = words(&until(events, TagEnd::Image));
                shown.push(raw(self.rules.picture(&dest_url, &alt)?));
            }
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                let dest_url = CowStr::from(self.rules.link(&dest_url)?);
                shown.push(Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    id,
                }));
            }
            Event::Html(text) | Event::InlineHtml(text) => {
                if !text.trim().is_empty() && !text.trim_start().starts_with("<!--") {
                    return Err(Error::about("HTML in a text is not taken", text));
                }
            }
            other => {
                self.hear(&other);
                shown.push(other);
            }
        }
        Ok(())
    }

    fn hear(&mut self, event: &Event<'_>) {
        let Some(found) = self.found.last_mut() else {
            return;
        };
        match event {
            Event::Text(text) | Event::Code(text) => found.text.push_str(text),
            Event::SoftBreak | Event::HardBreak | Event::End(_) => found.text.push(' '),
            _ => {}
        }
    }
}

fn level_of(level: u8) -> pulldown_cmark::HeadingLevel {
    pulldown_cmark::HeadingLevel::try_from(usize::from(level))
        .unwrap_or(pulldown_cmark::HeadingLevel::H6)
}

fn raw<'a>(html: impl Into<String>) -> Event<'a> {
    Event::Html(CowStr::from(html.into()))
}

fn figure(kind: &CodeBlockKind<'_>, text: &str) -> String {
    let info = match kind {
        CodeBlockKind::Fenced(info) => info.as_ref(),
        CodeBlockKind::Indented => "",
    };
    let mut parts = info.split_whitespace();
    let language = parts.next().unwrap_or_default();
    let file = parts.find_map(|part| part.strip_prefix("file="));
    let caption = file.map_or_else(String::new, |file| {
        format!("<figcaption>{}</figcaption>", escape(file))
    });
    format!(
        "<figure class=\"code\">{caption}<pre tabindex=\"0\"><code>{}</code></pre></figure>\n",
        coloured(text.trim_end(), language)
    )
}
