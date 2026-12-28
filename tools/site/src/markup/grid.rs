use pulldown_cmark::{Event, Tag, TagEnd, html};

use super::{Events, Found, Writer, escape, raw, until, words};
use crate::error::Result;

const TOO_LONG_FOR_A_CELL: usize = 300;

type Cell<'a> = Vec<Event<'a>>;

fn cells<'a>(events: &mut Events<'a>, end: TagEnd) -> Vec<Cell<'a>> {
    let mut row = until(events, end).into_iter();
    let mut found = Vec::new();
    while let Some(event) = row.next() {
        if matches!(event, Event::Start(Tag::TableCell)) {
            found.push(until(&mut row, TagEnd::TableCell));
        }
    }
    found
}

impl Writer<'_> {
    pub(super) fn table<'a>(
        &mut self,
        inside: Vec<Event<'a>>,
        shown: &mut Vec<Event<'a>>,
    ) -> Result<()> {
        let mut events = inside.into_iter();
        let mut head = Vec::new();
        let mut rows = Vec::new();
        while let Some(event) = events.next() {
            match event {
                Event::Start(Tag::TableHead) => head = cells(&mut events, TagEnd::TableHead),
                Event::Start(Tag::TableRow) => rows.push(cells(&mut events, TagEnd::TableRow)),
                _ => {}
            }
        }
        let is_long =
            |row: &Vec<Cell<'_>>| row.len() == 2 && words(&row[1]).len() > TOO_LONG_FOR_A_CELL;
        let text = if rows.iter().any(is_long) {
            self.entries(rows)?
        } else {
            self.grid(head, rows)?
        };
        shown.push(raw(text));
        Ok(())
    }

    fn cell(&mut self, cell: Cell<'_>) -> Result<String> {
        let mut shown = Vec::new();
        self.blocks(cell, &mut shown)?;
        let mut text = String::new();
        html::push_html(&mut text, shown.into_iter());
        if let Some(found) = self.found.last_mut() {
            found.text.push(' ');
        }
        Ok(text)
    }

    fn grid(&mut self, head: Vec<Cell<'_>>, rows: Vec<Vec<Cell<'_>>>) -> Result<String> {
        let mut text = String::from("<div class=\"table\" tabindex=\"0\"><table>");
        if head.iter().any(|cell| !cell.is_empty()) {
            text.push_str("<thead><tr>");
            for cell in head {
                let name = self.cell(cell)?;
                let tag = if name.is_empty() { "td" } else { "th" };
                text.push_str(&format!("<{tag}>{name}</{tag}>"));
            }
            text.push_str("</tr></thead>");
        }
        text.push_str("<tbody>");
        for row in rows {
            text.push_str("<tr>");
            for cell in row {
                text.push_str(&format!("<td>{}</td>", self.cell(cell)?));
            }
            text.push_str("</tr>");
        }
        text.push_str("</tbody></table></div>\n");
        Ok(text)
    }

    fn entries(&mut self, rows: Vec<Vec<Cell<'_>>>) -> Result<String> {
        let mut text = String::from("<dl class=\"entries\">");
        for mut row in rows {
            let about = row.pop().unwrap_or_default();
            let name = row.pop().unwrap_or_default();
            let id: String = words(&name)
                .chars()
                .take_while(|one| one.is_alphanumeric())
                .collect();
            let title = words(&name);
            self.found.push(Found {
                id: id.clone(),
                title,
                text: String::new(),
            });
            let id = escape(&id);
            text.push_str(&format!(
                "<div id=\"{id}\"><dt>{}</dt><dd>{}</dd></div>",
                self.cell(name)?,
                self.cell(about)?
            ));
        }
        text.push_str("</dl>\n");
        Ok(text)
    }
}
