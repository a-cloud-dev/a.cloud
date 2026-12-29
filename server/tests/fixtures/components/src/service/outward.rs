use std::cell::RefCell;
use std::collections::HashMap;

use super::acloud::service::connections::{self as server, Event, LookupKind, SignInForm, Trust};
use super::say;

thread_local! {
    static OWNERS: RefCell<HashMap<u64, u64>> = RefCell::default();
}

fn owner(line: u64) -> Option<u64> {
    OWNERS.with_borrow(|owners| owners.get(&line).copied())
}

fn owned(owner: u64) -> Vec<u64> {
    OWNERS.with_borrow(|owners| {
        let mine = owners.iter().filter(|(_, by)| **by == owner);
        mine.map(|(line, _)| *line).collect()
    })
}

fn forget(line: u64) {
    OWNERS.with_borrow_mut(|owners| owners.remove(&line));
}

fn trust(word: &str) -> Option<Trust> {
    match word {
        "any" => Some(Trust::Any),
        "verified" => Some(Trust::Verified),
        _ => None,
    }
}

fn kind(word: &str) -> LookupKind {
    match word {
        "mx" => LookupKind::Mx,
        "txt" => LookupKind::Txt,
        "ptr" => LookupKind::Ptr,
        "tlsa" => LookupKind::Tlsa,
        _ => LookupKind::Addresses,
    }
}

pub(super) fn obeyed(connection: u64, word: &str, rest: &str) -> bool {
    let words: Vec<&str> = rest.split(' ').collect();
    let begun = match (word, words.as_slice()) {
        ("connect", [name, host, port, encryption @ ..]) => {
            let port = port.parse().unwrap_or(0);
            let encryption = encryption.first().copied().and_then(trust);
            Some(server::connect(name, host, port, encryption))
        }
        ("find", [what, name]) => Some(server::look_up(kind(what), name)),
        ("sign-in", [name, form @ ..]) => {
            let form = match form {
                [user] => SignInForm::Plain((*user).to_owned()),
                _ => SignInForm::Login,
            };
            owned(connection)
                .first()
                .map(|line| server::send_secret(*line, name, &form))
        }
        ("sign-in-here", [name]) => {
            Some(server::send_secret(connection, name, &SignInForm::Login))
        }
        ("work", _) => Some(server::attend()),
        ("trouble", [name]) => {
            server::trouble(name, None);
            None
        }
        ("trouble", [name, text]) => {
            server::trouble(name, Some(text));
            None
        }
        ("attend", [name]) => {
            for line in owned(connection) {
                server::listen(line, name);
            }
            None
        }
        ("pass", _) => {
            let text = format!("{rest}\r\n");
            owned(connection)
                .iter()
                .for_each(|line| server::send(*line, text.as_bytes()));
            None
        }
        ("encrypt", _) => {
            let trust = trust(rest).unwrap_or(Trust::Verified);
            owned(connection)
                .iter()
                .for_each(|line| server::encrypt(*line, trust));
            None
        }
        ("hang", _) => {
            owned(connection)
                .iter()
                .for_each(|line| server::close(*line));
            None
        }
        _ => return false,
    };
    if let Some(line) = begun {
        OWNERS.with_borrow_mut(|owners| owners.insert(line, connection));
    }
    true
}

pub(super) fn heard(event: Event) -> Option<Event> {
    match event {
        Event::Opened(opening) => {
            let owner = owner(opening.connection)?;
            match opening.peer {
                Ok(peer) => {
                    say(owner, &format!("opened {peer}"));
                    server::receive(opening.connection);
                }
                Err(failure) => {
                    forget(opening.connection);
                    say(owner, &format!("not opened {failure:?}"));
                }
            }
        }
        Event::Found(findings) => {
            let owner = owner(findings.lookup)?;
            forget(findings.lookup);
            say(owner, &format!("found {:?}", findings.answer));
        }
        Event::Answered(outcome) if owner(outcome.step).is_some() => {
            let owner = owner(outcome.step)?;
            forget(outcome.step);
            say(owner, &format!("key {:?}", outcome.answer));
        }
        Event::Received(chunk) if owner(chunk.connection).is_some() => {
            let text = String::from_utf8_lossy(&chunk.bytes);
            say(owner(chunk.connection)?, &format!("heard {}", text.trim()));
            server::receive(chunk.connection);
        }
        Event::Secured(line) if owner(line).is_some() => {
            say(owner(line)?, "secured");
            server::receive(line);
        }
        Event::Closed(ending) if owner(ending.connection).is_some() => {
            say(owner(ending.connection)?, &format!("gone {}", ending.reason));
            forget(ending.connection);
        }
        Event::Told(news) if owner(news.connection).is_some() => {
            say(owner(news.connection)?, &format!("work told {}", news.text));
        }
        Event::Stopping(line) if owner(line).is_some() => {
            say(owner(line)?, "work stops");
            server::close(line);
        }
        other => return Some(other),
    }
    None
}
