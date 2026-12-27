pub const CHUNK_TARGET: usize = 700;
pub const CHUNK_LIMIT: usize = 1100;
pub const OVERLAP: usize = 100;
pub const MAX_CHUNKS: usize = 2000;
pub const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    German,
    English,
    Simple,
}

impl Lang {
    pub const fn name(self) -> &'static str {
        match self {
            Self::German => "german",
            Self::English => "english",
            Self::Simple => "simple",
        }
    }
}

const GERMAN: [&str; 24] = [
    "der", "die", "das", "und", "ist", "nicht", "ein", "eine", "mit", "für", "auf", "dem", "den",
    "von", "zu", "wir", "sie", "ich", "auch", "werden", "wurde", "bei", "sich", "als",
];
const ENGLISH: [&str; 24] = [
    "the", "and", "is", "of", "to", "in", "that", "it", "for", "with", "was", "are", "this", "on",
    "be", "as", "at", "by", "we", "you", "not", "from", "have", "will",
];

pub fn detect(text: &str) -> Lang {
    let (mut german, mut english) = (0usize, 0usize);
    for word in text.split(|c: char| !c.is_alphabetic()).take(400) {
        let word = word.to_lowercase();
        german += usize::from(GERMAN.contains(&word.as_str()));
        english += usize::from(ENGLISH.contains(&word.as_str()));
    }
    if german == 0 && english == 0 {
        Lang::Simple
    } else if german >= english {
        Lang::German
    } else {
        Lang::English
    }
}

fn cut_at(text: &str, limit: usize) -> usize {
    if text.len() <= limit {
        return text.len();
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let head = &text[..end];
    head.rfind(". ")
        .map(|at| at + 1)
        .or_else(|| head.rfind(char::is_whitespace))
        .filter(|at| *at > limit / 3)
        .unwrap_or(end)
}

fn pieces(paragraph: &str) -> Vec<&str> {
    let mut rest = paragraph.trim();
    let mut out = Vec::new();
    while !rest.is_empty() {
        let end = cut_at(rest, CHUNK_LIMIT);
        out.push(rest[..end].trim());
        rest = rest[end..].trim_start();
    }
    out
}

fn tail(text: &str) -> &str {
    if text.len() <= OVERLAP {
        return "";
    }
    let mut start = text.len() - OVERLAP;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    match text[start..].find(char::is_whitespace) {
        Some(at) => text[start + at..].trim_start(),
        None => "",
    }
}

pub fn chunks(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let capped = &text[..cut_at(text, MAX_TEXT_BYTES)];
    for paragraph in capped.split("\n\n").flat_map(pieces) {
        if paragraph.is_empty() {
            continue;
        }
        if !current.is_empty() && current.len() + paragraph.len() > CHUNK_TARGET {
            let carry = tail(&current).to_owned();
            out.push(std::mem::take(&mut current));
            current = carry;
        }
        if !current.is_empty() {
            current.push_str("\n\n");
        }
        current.push_str(paragraph);
        if out.len() >= MAX_CHUNKS {
            return out;
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out.truncate(MAX_CHUNKS);
    out
}

pub fn storable(text: String) -> String {
    if text.contains('\0') {
        text.replace('\0', " ")
    } else {
        text
    }
}

pub fn digest(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}
