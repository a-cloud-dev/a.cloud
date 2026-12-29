mod echo;

use base64::{Engine, engine::general_purpose::STANDARD};

pub(super) use echo::Echo;

const LONGEST_LINE: usize = 8 * 1024;
const LONGEST_COMMAND: usize = 510;
pub(super) const LONGEST_USER: usize = 320;

pub enum SignInForm {
    Plain(String),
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
enum Protocol {
    Smtp,
    Imap,
}

#[derive(Clone, Copy)]
enum Command {
    Greeting,
    Encryption,
    Key(Wanted),
}

#[derive(Clone, Copy)]
enum Stage {
    Arriving,
    Free(Protocol),
    Waiting(Protocol, Command),
    Encrypting(Protocol),
    Ready(Protocol, Wanted),
    Over,
}

enum Reply {
    Part,
    Aside,
    Question,
    Granted,
    Refused,
    Strange,
}

pub(super) struct SignIn {
    stage: Stage,
    tag: String,
    said: Vec<u8>,
    heard: Vec<u8>,
}

fn welcomed(line: &str) -> Stage {
    match line.split(' ').next() {
        Some("220") => Stage::Free(Protocol::Smtp),
        Some("*") if line.starts_with("* OK") => Stage::Free(Protocol::Imap),
        _ if line.starts_with("220-") => Stage::Arriving,
        _ => Stage::Over,
    }
}

fn mechanism(name: &str) -> Option<Command> {
    match name {
        "PLAIN" => Some(Command::Key(Wanted::Plain)),
        "LOGIN" => Some(Command::Key(Wanted::User)),
        _ => None,
    }
}

fn command(protocol: Protocol, words: &[&str]) -> Option<Command> {
    match (protocol, words) {
        (Protocol::Smtp, ["NOOP"] | ["EHLO" | "HELO" | "LHLO", _])
        | (Protocol::Imap, ["NOOP" | "CAPABILITY"] | ["ID", ..]) => Some(Command::Greeting),
        (_, ["STARTTLS"]) => Some(Command::Encryption),
        (Protocol::Smtp, ["AUTH", name]) | (Protocol::Imap, ["AUTHENTICATE", name]) => {
            mechanism(name)
        }
        _ => None,
    }
}

fn is_user(line: &str) -> bool {
    let user = STANDARD.decode(line).ok();
    let user = user.and_then(|user| String::from_utf8(user).ok());
    user.is_some_and(|user| SignInForm::Plain(user).is_sensible())
}

fn reply_of_smtp(line: &str) -> Reply {
    let (code, rest) = line.split_at_checked(3).unwrap_or((line, ""));
    let is_code = code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_digit());
    match (rest.bytes().next(), code.bytes().next()) {
        _ if !is_code || code == "421" => Reply::Strange,
        (Some(b'-'), _) => Reply::Part,
        (Some(b' ') | None, _) if code == "334" => Reply::Question,
        (Some(b' ') | None, Some(b'2')) => Reply::Granted,
        (Some(b' ') | None, Some(b'4' | b'5')) => Reply::Refused,
        _ => Reply::Strange,
    }
}

fn reply_of_imap(line: &str, tag: &str) -> Reply {
    let mut words = line.splitn(3, ' ');
    match (words.next(), words.next()) {
        _ if line.ends_with('}') => Reply::Strange,
        (Some("*"), Some("BYE")) => Reply::Strange,
        (Some("*"), Some(_)) => Reply::Aside,
        (Some("+"), _) => Reply::Question,
        (Some(first), Some("OK")) if first == tag => Reply::Granted,
        (Some(first), Some("NO" | "BAD")) if first == tag => Reply::Refused,
        _ => Reply::Strange,
    }
}

fn next_line(held: &mut Vec<u8>) -> Option<String> {
    let end = held.iter().position(|byte| *byte == b'\n')?;
    let line: Vec<u8> = held.drain(..=end).collect();
    let line = line.strip_suffix(b"\r\n").unwrap_or(&line);
    Some(String::from_utf8_lossy(line).into_owned())
}

fn is_clean(line: &str) -> bool {
    !line.chars().any(char::is_control)
}

impl SignIn {
    pub(super) const fn new() -> Self {
        Self {
            stage: Stage::Arriving,
            tag: String::new(),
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
            let is_simple = is_clean(&line) && line.is_ascii() && line.len() <= LONGEST_COMMAND;
            self.stage = match self.stage {
                Stage::Free(protocol) if is_simple => self.asked(protocol, &line),
                Stage::Ready(protocol, Wanted::User) if is_simple && is_user(&line) => {
                    Stage::Waiting(protocol, Command::Key(Wanted::Login))
                }
                _ => Stage::Over,
            };
        }
        self.end_if_too_long();
    }

    fn asked(&mut self, protocol: Protocol, line: &str) -> Stage {
        let upper = line.to_ascii_uppercase();
        let mut words: Vec<&str> = upper.split(' ').collect();
        if line.contains('{') {
            return Stage::Over;
        }
        if matches!(protocol, Protocol::Imap) {
            let tag = line.split(' ').next().unwrap_or_default();
            if tag.is_empty() || !tag.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
                return Stage::Over;
            }
            tag.clone_into(&mut self.tag);
            words.remove(0);
        }
        command(protocol, &words).map_or(Stage::Over, |asked| Stage::Waiting(protocol, asked))
    }

    pub(super) fn heard(&mut self, bytes: &[u8]) {
        if matches!(self.stage, Stage::Over) {
            return;
        }
        self.heard.extend_from_slice(bytes);
        while let Some(line) = next_line(&mut self.heard) {
            self.stage = self.answered(&line);
        }
        self.end_if_too_long();
    }

    fn answered(&self, line: &str) -> Stage {
        let protocol = match self.stage {
            _ if !is_clean(line) => return Stage::Over,
            Stage::Arriving => return welcomed(line),
            Stage::Free(protocol) | Stage::Waiting(protocol, _) | Stage::Ready(protocol, _) => {
                protocol
            }
            Stage::Encrypting(_) | Stage::Over => return Stage::Over,
        };
        let reply = match protocol {
            Protocol::Smtp => reply_of_smtp(line),
            Protocol::Imap => reply_of_imap(line, &self.tag),
        };
        match (self.stage, reply) {
            (stage, Reply::Aside) | (stage @ Stage::Waiting(..), Reply::Part) => stage,
            (Stage::Waiting(_, Command::Greeting), Reply::Granted | Reply::Refused)
            | (Stage::Waiting(_, Command::Encryption), Reply::Refused) => Stage::Free(protocol),
            (Stage::Waiting(_, Command::Encryption), Reply::Granted) => Stage::Encrypting(protocol),
            (Stage::Waiting(_, Command::Key(wanted)), Reply::Question) => {
                Stage::Ready(protocol, wanted)
            }
            _ => Stage::Over,
        }
    }

    fn end_if_too_long(&mut self) {
        if self.said.len().max(self.heard.len()) > LONGEST_LINE {
            self.end();
        }
    }

    pub(super) fn encrypted(&mut self) {
        self.stage = match self.stage {
            Stage::Arriving if self.is_silent() => Stage::Arriving,
            Stage::Encrypting(protocol) if self.is_silent() => Stage::Free(protocol),
            _ => Stage::Over,
        };
    }

    fn is_silent(&self) -> bool {
        self.said.is_empty() && self.heard.is_empty()
    }

    pub(super) fn awaits(&self, form: &SignInForm) -> bool {
        let Stage::Ready(_, wanted) = self.stage else {
            return false;
        };
        let is_fitting = match form {
            SignInForm::Plain(_) => wanted == Wanted::Plain,
            SignInForm::Login => wanted == Wanted::Login,
        };
        is_fitting && self.is_silent()
    }

    pub(super) fn end(&mut self) {
        self.stage = Stage::Over;
        self.said = Vec::new();
        self.heard = Vec::new();
    }
}

#[cfg(test)]
mod tests;
