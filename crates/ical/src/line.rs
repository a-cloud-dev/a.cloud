use crate::error::{Error, Result};

const FOLD_AT: usize = 75;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prop {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub value: String,
    source: Option<String>,
}

pub struct Logical {
    text: String,
    source: String,
}

fn physical(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .filter(|line| !line.is_empty())
}

fn continues(line: &str) -> bool {
    line.starts_with([' ', '\t'])
}

pub fn unfold(text: &str, max_lines: usize) -> Result<Vec<Logical>> {
    let mut lines: Vec<Logical> = Vec::new();
    for line in physical(text) {
        if let Some(logical) = lines.last_mut().filter(|_| continues(line)) {
            logical.text.push_str(&line[1..]);
            logical.source.push_str("\r\n");
            logical.source.push_str(line);
            continue;
        }
        if lines.len() == max_lines {
            return Err(Error::TooManyLines);
        }
        lines.push(Logical {
            text: line.to_owned(),
            source: line.to_owned(),
        });
    }
    Ok(lines)
}

fn split_unquoted(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut quoted) = (0, false);
    for (index, character) in text.char_indices() {
        if character == '"' {
            quoted = !quoted;
        } else if character == separator && !quoted {
            parts.push(&text[start..index]);
            start = index + 1;
        }
    }
    parts.push(&text[start..]);
    parts
}

fn colon_index(line: &str) -> Option<usize> {
    let mut quoted = false;
    for (index, character) in line.char_indices() {
        match character {
            '"' => quoted = !quoted,
            ':' if !quoted => return Some(index),
            _ => {}
        }
    }
    None
}

impl Prop {
    pub fn new(name: &str, params: &[(&str, &str)], value: &str) -> Self {
        Self {
            name: name.to_ascii_uppercase(),
            params: params
                .iter()
                .map(|(key, val)| (key.to_ascii_uppercase(), (*val).to_owned()))
                .collect(),
            value: value.to_owned(),
            source: None,
        }
    }

    pub(crate) fn parse(line: Logical) -> Result<Self> {
        let logical = line.text.as_str();
        let colon = colon_index(logical).ok_or(Error::NoColon)?;
        let mut head = split_unquoted(&logical[..colon], ';').into_iter();
        let name = head.next().unwrap_or_default().to_ascii_uppercase();
        if name.is_empty() {
            return Err(Error::NoName);
        }
        let params = head
            .map(|part| match part.split_once('=') {
                Some((key, value)) => (key.to_ascii_uppercase(), value.to_owned()),
                None => (part.to_ascii_uppercase(), String::new()),
            })
            .collect();
        Ok(Self {
            name,
            params,
            value: logical[colon + 1..].to_owned(),
            source: Some(line.source),
        })
    }

    pub fn param(&self, key: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.trim_matches('"'))
    }

    pub fn with_param(mut self, key: &str, value: &str) -> Self {
        self.source = None;
        let key = key.to_ascii_uppercase();
        match self.params.iter_mut().find(|(name, _)| *name == key) {
            Some(existing) => existing.1 = value.to_owned(),
            None => self.params.push((key, value.to_owned())),
        }
        self
    }

    pub fn without_param(mut self, key: &str) -> Self {
        self.source = None;
        self.params.retain(|(name, _)| name != key);
        self
    }

    pub fn with_value(mut self, value: &str) -> Self {
        self.source = None;
        value.clone_into(&mut self.value);
        self
    }

    pub(crate) fn write(&self, out: &mut String) {
        if let Some(source) = &self.source {
            out.push_str(source);
            return;
        }
        let mut line = self.name.clone();
        for (key, value) in &self.params {
            line.push(';');
            line.push_str(key);
            if !value.is_empty() {
                line.push('=');
                line.push_str(value);
            }
        }
        line.push(':');
        line.push_str(&self.value);
        fold(&line, out);
    }
}

fn fold(line: &str, out: &mut String) {
    let mut width = 0;
    for character in line.chars() {
        let size = character.len_utf8();
        if width + size > FOLD_AT {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(character);
        width += size;
    }
}

pub fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match characters.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

pub fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str(r"\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            other => out.push(other),
        }
    }
    out
}
