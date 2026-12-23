use mail_parser::MessageParser;
use mailcraft_html::{MAX_INPUT, escape, from_text, quotable, quote_to_text};

use super::display::html_of;

const MAX_QUOTE: usize = 384 * 1024;

pub(super) struct Quote {
    pub text: String,
    pub html: String,
}

fn cut(text: &str, room: usize) -> &str {
    let mut end = text.len().min(room);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn when(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0)
        .map(|at| at.format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_default()
}

pub(super) fn quoted(raw: &[u8]) -> Option<Quote> {
    let message = MessageParser::default().parse(raw)?;
    let author = message
        .from()
        .and_then(|from| from.first())
        .map(|who| {
            let address = who.address().unwrap_or_default();
            match who.name() {
                Some(name) => format!("{name} <{address}>"),
                None => format!("<{address}>"),
            }
        })
        .unwrap_or_default();
    let date = message.date().map(|d| when(d.to_timestamp()));
    let heading = [author, date.unwrap_or_default()].join(", ");
    let (text, html) = match html_of(&message) {
        Some(source) => {
            let source = cut(&source, MAX_INPUT);
            let clean = quotable(source);
            let text = quote_to_text(&clean);
            let clean = if clean.len() <= MAX_QUOTE {
                clean
            } else {
                from_text(cut(&text, MAX_QUOTE / 2))
            };
            (text, clean)
        }
        None => {
            let text = message.body_text(0).unwrap_or_default().into_owned();
            let html = from_text(cut(&text, MAX_QUOTE / 2));
            (text, html)
        }
    };
    let lines: String = cut(&text, MAX_QUOTE)
        .lines()
        .map(|line| format!("> {line}\n"))
        .collect();
    Some(Quote {
        text: format!("\n\n{heading}:\n{lines}"),
        html: format!(
            "<p>{}:</p><blockquote>{html}</blockquote>",
            escape(&heading)
        ),
    })
}
