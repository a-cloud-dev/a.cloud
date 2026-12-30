use std::collections::BTreeMap;

use regex::Regex;

use crate::error::{Error, Result};
use crate::repo::SourceFile;

const NOTES: &str = "docs/releases/";
const FENCE: &str = "```";
const LINK: &str = r#"\]\(([^)\s]+)\)|(?:src|href)="([^"]+)""#;
const SPAN: &str = "`([^`]+)`";

pub struct Patterns {
    link: Regex,
    span: Regex,
}

pub struct Page {
    pub file: SourceFile,
    pub prose: String,
}

pub fn pattern(source: &str) -> Result<Regex> {
    Regex::new(source).map_err(|error| Error::new(error.to_string()))
}

impl Patterns {
    pub fn new() -> Result<Self> {
        Ok(Self {
            link: pattern(LINK)?,
            span: pattern(SPAN)?,
        })
    }

    pub fn links<'a>(&'a self, page: &'a Page) -> impl Iterator<Item = (usize, &'a str)> {
        let found = self.link.captures_iter(&page.prose);
        found
            .filter(|link| !self.is_in_a_span(page, link.get(0).map_or(0, |all| all.start())))
            .filter_map(|link| link.get(1).or_else(|| link.get(2)))
            .map(|to| (to.start(), to.as_str()))
            .filter(|(_, to)| !to.contains("://") && !to.starts_with("mailto:"))
    }

    pub fn spans<'a>(&'a self, page: &'a Page) -> impl Iterator<Item = (usize, &'a str)> {
        let found = self.span.captures_iter(&page.prose);
        found
            .filter_map(|span| span.get(1))
            .map(|inside| (inside.start(), inside.as_str()))
    }

    fn is_in_a_span(&self, page: &Page, offset: usize) -> bool {
        self.spans(page)
            .any(|(start, inside)| (start..start + inside.len()).contains(&offset))
    }
}

impl Page {
    pub fn new(file: SourceFile) -> Self {
        let prose = without_fences(&file.text);
        Self { file, prose }
    }

    pub fn is_note(&self) -> bool {
        self.file.rel.starts_with(NOTES)
    }

    pub fn has_heading(&self, anchor: &str) -> bool {
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        self.prose
            .lines()
            .filter_map(|line| {
                line.trim_start_matches('#')
                    .strip_prefix(' ')
                    .map(|text| (line, text))
            })
            .filter(|(line, _)| line.starts_with('#'))
            .any(|(_, text)| {
                let name = anchor_of(text);
                let before = seen.entry(name.clone()).or_default();
                *before += 1;
                match *before {
                    1 => name == anchor,
                    count => format!("{name}-{}", count - 1) == anchor,
                }
            })
    }
}

fn without_fences(text: &str) -> String {
    let mut is_inside = false;
    text.split_inclusive('\n')
        .map(|line| {
            let is_fence = line.trim_start().starts_with(FENCE);
            let is_hidden = is_inside || is_fence;
            is_inside ^= is_fence;
            if is_hidden {
                blank(line)
            } else {
                line.to_owned()
            }
        })
        .collect()
}

fn blank(line: &str) -> String {
    line.bytes()
        .map(|byte| if byte == b'\n' { '\n' } else { ' ' })
        .collect()
}

fn anchor_of(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter(|letter| letter.is_alphanumeric() || matches!(letter, ' ' | '-' | '_'))
        .map(|letter| if letter == ' ' { '-' } else { letter })
        .collect()
}
