use base64::{Engine, engine::general_purpose::STANDARD};
use wasmtime::component::{ComponentType, Lift, Lower};

const LONGEST_LINE: usize = 8 * 1024;
const LONGEST_USER: usize = 320;
const WATCHED_BYTES: usize = 64 * 1024;
const SHORTEST_WATCHED: usize = 8;

#[derive(ComponentType, Lift, Lower, Clone, Debug, PartialEq, Eq)]
#[component(variant)]
pub enum SignInForm {
    #[component(name = "plain")]
    Plain(String),
    #[component(name = "login")]
    Login,
}

pub struct KeptKey(String);

impl KeptKey {
    pub const fn new(key: String) -> Self {
        Self(key)
    }
}

impl SignInForm {
    pub(super) fn is_sensible(&self) -> bool {
        match self {
            Self::Plain(user) => {
                (1..=LONGEST_USER).contains(&user.len()) && !user.chars().any(char::is_control)
            }
            Self::Login => true,
        }
    }

    pub(super) fn answer(&self, key: &KeptKey) -> String {
        match self {
            Self::Plain(user) => STANDARD.encode(format!("\0{user}\0{}", key.0)),
            Self::Login => STANDARD.encode(&key.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Wanted {
    Plain,
    User,
    Login,
}

#[derive(Clone, Copy)]
enum Stage {
    Greeting,
    Asked(Wanted),
    Ready(Wanted),
    Over,
}

pub(super) struct SignIn {
    stage: Stage,
    said: Vec<u8>,
    heard: Vec<u8>,
}

fn mechanism(name: &str) -> Option<Wanted> {
    match name {
        "PLAIN" => Some(Wanted::Plain),
        "LOGIN" => Some(Wanted::User),
        _ => None,
    }
}

fn is_tag(word: &str) -> bool {
    word.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn after_greeting(line: &str) -> Stage {
    let line = line.to_ascii_uppercase();
    let words: Vec<&str> = line.split(' ').collect();
    let is_harmless = !line.contains('{')
        && match words.as_slice() {
            ["NOOP" | "CAPA" | "STARTTLS" | "STLS"] | ["EHLO" | "HELO" | "LHLO", _] => true,
            [tag, "NOOP" | "CAPABILITY" | "STARTTLS"] | [tag, "ID", ..] => is_tag(tag),
            _ => false,
        };
    if is_harmless {
        return Stage::Greeting;
    }
    let asked = match words.as_slice() {
        ["AUTH", name] => mechanism(name),
        [tag, "AUTHENTICATE", name] if is_tag(tag) => mechanism(name),
        _ => None,
    };
    asked.map_or(Stage::Over, Stage::Asked)
}

fn is_challenge(line: &str) -> bool {
    ["+", "334"].iter().any(|start| {
        let rest = line.strip_prefix(start);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

fn next_line(held: &mut Vec<u8>) -> Option<Option<String>> {
    let end = held.iter().position(|byte| *byte == b'\n')?;
    let mut line: Vec<u8> = held.drain(..=end).collect();
    line.pop();
    line.pop_if(|last| *last == b'\r');
    let text = String::from_utf8(line).ok();
    Some(text.filter(|text| !text.chars().any(char::is_control)))
}

impl SignIn {
    pub(super) const fn new() -> Self {
        Self {
            stage: Stage::Greeting,
            said: Vec::new(),
            heard: Vec::new(),
        }
    }

    pub(super) fn said(&mut self, bytes: &[u8]) {
        if matches!(self.stage, Stage::Over) {
            return;
        }
        self.said.extend_from_slice(bytes);
        while let Some(line) = next_line(&mut self.said) {
            self.stage = match (self.stage, line) {
                (Stage::Greeting, Some(line)) => after_greeting(&line),
                (Stage::Ready(Wanted::User), Some(line)) if STANDARD.decode(&line).is_ok() => {
                    Stage::Asked(Wanted::Login)
                }
                _ => Stage::Over,
            };
        }
        self.end_if_too_long();
    }

    pub(super) fn heard(&mut self, bytes: &[u8]) {
        if matches!(self.stage, Stage::Over) {
            return;
        }
        self.heard.extend_from_slice(bytes);
        while let Some(line) = next_line(&mut self.heard) {
            let line = line.unwrap_or_default();
            self.stage = match self.stage {
                Stage::Asked(wanted) if is_challenge(&line) => Stage::Ready(wanted),
                Stage::Asked(_) | Stage::Ready(_) if !line.starts_with("* ") => Stage::Greeting,
                stage => stage,
            };
        }
        self.end_if_too_long();
    }

    fn end_if_too_long(&mut self) {
        if self.said.len().max(self.heard.len()) > LONGEST_LINE {
            self.end();
        }
    }

    pub(super) fn encrypted(&mut self) {
        let is_early = matches!(self.stage, Stage::Greeting) && self.said.is_empty();
        self.heard.clear();
        if !is_early {
            self.end();
        }
    }

    pub(super) fn awaits(&self, form: &SignInForm) -> bool {
        let Stage::Ready(wanted) = self.stage else {
            return false;
        };
        let is_fitting = match form {
            SignInForm::Plain(_) => wanted == Wanted::Plain,
            SignInForm::Login => wanted == Wanted::Login,
        };
        is_fitting && self.said.is_empty() && self.heard.is_empty()
    }

    pub(super) fn end(&mut self) {
        self.stage = Stage::Over;
        self.said = Vec::new();
        self.heard = Vec::new();
    }
}

pub(super) struct Echo {
    forms: Vec<Vec<u8>>,
    held: Vec<u8>,
    left: usize,
}

impl Echo {
    pub(super) fn new(answer: String, key: KeptKey) -> Self {
        let mut forms = vec![answer.into_bytes(), key.0.into_bytes()];
        forms.retain(|form| form.len() >= SHORTEST_WATCHED);
        Self {
            forms,
            held: Vec::new(),
            left: WATCHED_BYTES,
        }
    }

    pub(super) const fn is_over(&self) -> bool {
        self.left == 0
    }

    pub(super) fn let_through(&mut self, bytes: Vec<u8>) -> Option<Vec<u8>> {
        self.held.extend_from_slice(&bytes);
        let is_repeated = |form: &Vec<u8>| self.held.windows(form.len()).any(|part| part == form);
        if self.forms.iter().any(is_repeated) {
            return None;
        }
        self.left = self.left.saturating_sub(bytes.len());
        let begun = if self.is_over() { 0 } else { self.begun() };
        let kept = self.held.split_off(self.held.len() - begun);
        Some(std::mem::replace(&mut self.held, kept))
    }

    fn begun(&self) -> usize {
        let of_form = |form: &Vec<u8>| {
            let most = self.held.len().min(form.len() - 1);
            (1..=most)
                .rev()
                .find(|count| self.held.ends_with(&form[..*count]))
        };
        self.forms.iter().filter_map(of_form).max().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests;
