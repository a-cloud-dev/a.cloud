use std::collections::{BTreeMap, BTreeSet};

use super::texts::Text;
use super::{Reader, entries};
use crate::config::{Entry, Menu};
use crate::error::{Error, Result};
use crate::markup::Rules;

const PICTURES: &str = "site/pictures";

pub struct Places(BTreeMap<(String, String), BTreeMap<String, String>>);

impl Places {
    pub fn new(menu: &Menu, texts: &BTreeMap<String, Text>, base: &str) -> Result<Self> {
        let mut all: BTreeMap<_, BTreeMap<String, String>> = BTreeMap::new();
        for (part, entry) in entries(menu) {
            let text = &texts[&entry.from];
            let url = format!("{base}docs/{part}/{}/", entry.path);
            let known = all
                .entry((text.source.clone(), text.file.clone()))
                .or_default();
            known.entry(String::new()).or_insert_with(|| url.clone());
            for (at, range) in text.pieces_of(entry)?.into_iter().enumerate() {
                for (index, heading) in text.headings_in(&range).iter().enumerate() {
                    let is_title = at == 0 && index == 0;
                    let to = if is_title {
                        url.clone()
                    } else {
                        format!("{url}#{}", heading.id)
                    };
                    known.insert(heading.id.clone(), to);
                }
            }
        }
        Ok(Self(all))
    }

    fn of(&self, source: &str, file: &str) -> Option<&BTreeMap<String, String>> {
        self.0.get(&(source.to_owned(), file.to_owned()))
    }
}

pub struct Linker<'a> {
    reader: &'a Reader<'a>,
    entry: &'a Entry,
    text: &'a Text,
    places: &'a Places,
    used: BTreeSet<&'a str>,
}

impl<'a> Linker<'a> {
    pub fn new(
        reader: &'a Reader<'a>,
        entry: &'a Entry,
        text: &'a Text,
        places: &'a Places,
    ) -> Self {
        Self {
            reader,
            entry,
            text,
            places,
            used: BTreeSet::new(),
        }
    }

    pub fn finish(self) -> Result<()> {
        let unused = self.entry.picture.iter().find(|picture| {
            let name = picture.under.as_str();
            !self.used.contains(name)
        });
        unused.map_or(Ok(()), |picture| {
            Err(Error::about(
                "a picture stands under a heading that is not there",
                &picture.under,
            ))
        })
    }
}

impl Rules for Linker<'_> {
    fn link(&mut self, to: &str) -> Result<String> {
        if to.starts_with("https://") || to.starts_with("http://") || to.starts_with("mailto:") {
            return Ok(to.to_owned());
        }
        let (file, anchor) = to.split_once('#').unwrap_or((to, ""));
        let sources = self.reader.sources;
        let named = file.split_once(':');
        let (name, file) = match named.filter(|(name, _)| sources.contains_key(*name)) {
            Some((name, file)) => (name, file.to_owned()),
            None => (self.text.source.as_str(), beside(&self.text.file, file)?),
        };
        if let Some(known) = self.places.of(name, &file) {
            return known
                .get(anchor)
                .cloned()
                .ok_or_else(|| Error::about("a link leads to a heading that is not there", to));
        }
        let source = &sources[name];
        if !source.root.join(&file).exists() {
            return Err(Error::about("a link leads nowhere", to));
        }
        let anchor = if anchor.is_empty() {
            String::new()
        } else {
            format!("#{anchor}")
        };
        Ok(source.address_of(&file) + &anchor)
    }

    fn picture(&mut self, from: &str, alt: &str) -> Result<String> {
        if alt.trim().is_empty() {
            return Err(Error::about("a picture has no text that says it", from));
        }
        let file = beside(&self.text.file, from)?;
        let source = &self.reader.sources[&self.text.source];
        let to = format!("pictures/{}/{file}", self.text.source);
        let picture = self
            .reader
            .output
            .picture(&source.root.join(file), &to, alt)?;
        Ok(picture.html)
    }

    fn beside(&mut self, heading: &str) -> Result<String> {
        let mut shown = String::new();
        for picture in &self.entry.picture {
            if picture.under != heading {
                continue;
            }
            self.used.insert(&picture.under);
            let from = self.reader.sources["core"]
                .root
                .join(PICTURES)
                .join(&picture.file);
            let to = format!("pictures/{}", picture.file);
            let found = self.reader.output.picture(&from, &to, &picture.alt)?;
            shown.push_str(&format!(
                "<figure class=\"sample\">{}</figure>\n",
                found.html
            ));
        }
        Ok(shown)
    }
}

pub(super) fn beside(file: &str, to: &str) -> Result<String> {
    if to.is_empty() {
        return Ok(file.to_owned());
    }
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in to.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts
                    .pop()
                    .ok_or_else(|| Error::about("a link leaves its repository", to))?;
            }
            name => parts.push(name),
        }
    }
    Ok(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_read_from_its_file_and_stays_in_the_repository() {
        assert_eq!(beside("docs/a/b.md", "../c.md").unwrap(), "docs/c.md");
        assert_eq!(beside("docs/a.md", "").unwrap(), "docs/a.md");
        assert!(beside("docs/a.md", "../../c.md").is_err());
    }
}
