mod outward;

use std::collections::HashMap;

#[cfg(not(feature = "scanner"))]
wit_bindgen::generate!({
    path: ["../../../../crates/runtime/wit", "wit-service"],
    world: "vendor:scanners/part@1.0.0",
    generate_all,
});

#[cfg(feature = "scanner")]
wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../crates/runtime/wit",
        "wit-scanner",
    ],
    world: "vendor:scanner/app@1.0.0",
    generate_all,
});

#[cfg(feature = "scanner")]
use self::acloud::platform::{identity, live, secrets, sql, transactions};
use self::acloud::service::connections::{self as server, Event};

#[cfg(feature = "dated")]
mod dated {
    wit_bindgen::generate!({
        path: ["wit-dated-platform", "wit-dated-part"],
        world: "vendor:dated/part@1.0.0",
        generate_all,
    });

    use self::acloud::platform::live;

    pub fn ask_for_a_room() {
        let about = live::Subject {
            kind: "day".to_owned(),
            id: "today".to_owned(),
        };
        drop(live::read(&about));
    }
}

const MIB: usize = 1024 * 1024;

#[derive(Default)]
struct Talk {
    line: Vec<u8>,
    is_switching: bool,
    is_secure: bool,
    owed: usize,
    is_leaving: bool,
    is_staying: bool,
}

struct Part;

impl exports::acloud::service::part::Guest for Part {
    fn run() {
        assert!(!cfg!(feature = "broken"), "cannot begin");
        while cfg!(feature = "breathing") {
            server::breathe();
        }
        #[cfg(feature = "dated")]
        dated::ask_for_a_room();
        let mut talks: HashMap<u64, Talk> = HashMap::new();
        let mut steps: HashMap<u64, u64> = HashMap::new();
        loop {
            for event in server::wait(None) {
                handle(event, &mut talks, &mut steps);
            }
        }
    }
}

#[cfg(feature = "scanner")]
impl exports::acloud::service::steps::Guest for Part {
    fn run(name: String, input: Vec<u8>) -> Result<Vec<u8>, String> {
        let title = String::from_utf8_lossy(&input).into_owned();
        match name.as_str() {
            "who" => identity::current()
                .map(|actor| format!("{:?} {}", actor.kind, actor.display_name))
                .map_err(|error| format!("{error:?}")),
            "add" => store(title),
            "list" => listed(),
            "keep" => kept(&title),
            "tell" => told(&title),
            "tell-and-fail" => transactions::begin()
                .map_err(|error| format!("{error:?}"))
                .and_then(|()| told(&title))
                .and_then(|_| Err("told to fail".to_owned())),
            "fail" => Err("told to fail".to_owned()),
            "loop" => loop {
                std::hint::black_box(&title);
            },
            _ => Err(format!("no step is called {name}")),
        }
        .map(String::into_bytes)
    }
}

#[cfg(feature = "scanner")]
fn store(title: String) -> Result<String, String> {
    sql::execute(include_str!("../sql/add.sql"), &[sql::Value::Text(title)])
        .map(|_| "kept".to_owned())
        .map_err(|error| format!("{error:?}"))
}

#[cfg(feature = "scanner")]
fn kept(input: &str) -> Result<String, String> {
    let words: Vec<&str> = input.splitn(3, ' ').collect();
    let [name, host, value] = words.as_slice() else {
        return Err("a name, a server and a key".to_owned());
    };
    secrets::set(name, value, host)
        .map(|()| "kept".to_owned())
        .map_err(|error| format!("{error:?}"))
}

#[cfg(feature = "scanner")]
fn told(input: &str) -> Result<String, String> {
    let (name, text) = input.split_once(' ').unwrap_or((input, ""));
    live::tell(name, text)
        .map(|()| "passed on".to_owned())
        .map_err(|error| format!("{error:?}"))
}

#[cfg(feature = "scanner")]
fn listed() -> Result<String, String> {
    let found = sql::query(include_str!("../sql/list.sql"), &[]);
    let rows = found.map_err(|error| format!("{error:?}"))?.rows;
    let titles: Vec<&str> = rows
        .iter()
        .filter_map(|row| match row.first() {
            Some(sql::Value::Text(title)) => Some(title.as_str()),
            _ => None,
        })
        .collect();
    Ok(titles.join(","))
}

#[cfg(not(feature = "scanner"))]
fn listed() -> Result<String, String> {
    Err("no database".to_owned())
}

const PAGE: &str = "HTTP/1.1 200 OK^Content-Type: text/html^Connection: close^^\
<script>document.write('ow' + 'ned')</script>";

fn bytes(text: &str) -> Vec<u8> {
    text.replace('^', "\r\n").into_bytes()
}

fn greet(connection: u64, peer: &str, port: &str) {
    if let Some(junk) = port.strip_prefix("eager") {
        server::send(connection, &bytes(&format!("{junk}{PAGE}")));
        server::close(connection);
        return;
    }
    if !port.starts_with("mute") {
        say(connection, &format!("hello {peer} on {port}"));
    }
    server::receive(connection);
}

fn say(connection: u64, text: &str) {
    server::send(connection, format!("{text}\n").as_bytes());
}

fn handle(event: Event, talks: &mut HashMap<u64, Talk>, steps: &mut HashMap<u64, u64>) {
    let Some(event) = outward::heard(event) else {
        return;
    };
    match event {
        Event::Opened(_) | Event::Found(_) => {}
        Event::Arrived(new) => {
            talks.insert(new.connection, Talk::default());
            greet(new.connection, &new.peer, &new.port);
        }
        Event::Received(chunk) => {
            if let Some(talk) = talks.get_mut(&chunk.connection) {
                hear(chunk.connection, talk, &chunk.bytes, steps);
            }
        }
        Event::Sent(connection) => {
            if let Some(talk) = talks.get_mut(&connection) {
                owe(connection, talk);
            }
        }
        Event::Secured(connection) => {
            if let Some(talk) = talks.get_mut(&connection) {
                talk.is_switching = false;
                talk.is_secure = true;
                server::receive(connection);
            }
        }
        Event::Closed(ending) => {
            talks.remove(&ending.connection);
        }
        Event::Told(news) => say(
            news.connection,
            &format!("told {} {}", news.name, news.text),
        ),
        Event::Missed(connection) => say(connection, "missed"),
        Event::Answered(outcome) => {
            if let Some(connection) = steps.remove(&outcome.step) {
                let answer = match outcome.answer {
                    Ok(bytes) => format!("step {}", String::from_utf8_lossy(&bytes)),
                    Err(error) => format!("refused {error}"),
                };
                say(connection, &answer);
                leave(connection, talks, steps);
            }
        }
        Event::SignedIn(entry) => {
            let person = entry.person.unwrap_or_else(|| "nobody".to_owned());
            say(entry.connection, &format!("you are {person}"));
        }
        Event::Stopping(connection) => {
            if let Some(talk) = talks.get_mut(&connection) {
                talk.is_leaving = !talk.is_staying;
            }
            leave(connection, talks, steps);
        }
    }
}

fn leave(connection: u64, talks: &HashMap<u64, Talk>, steps: &HashMap<u64, u64>) {
    let is_leaving = talks.get(&connection).is_some_and(|talk| talk.is_leaving);
    if is_leaving && !steps.values().any(|waiting| *waiting == connection) {
        server::close(connection);
    }
}

fn hear(connection: u64, talk: &mut Talk, bytes: &[u8], steps: &mut HashMap<u64, u64>) {
    for byte in bytes {
        if *byte != b'\n' {
            talk.line.push(*byte);
            continue;
        }
        let line = String::from_utf8_lossy(&std::mem::take(&mut talk.line)).into_owned();
        obey(connection, talk, &line, steps);
        if talk.is_switching {
            return;
        }
    }
    server::receive(connection);
}

fn obey(connection: u64, talk: &mut Talk, line: &str, steps: &mut HashMap<u64, u64>) {
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    let number = || rest.parse::<usize>().unwrap_or(0);
    match word {
        "echo" => say(connection, rest),
        "secret" => say(connection, if talk.is_secure { "yes" } else { "no" }),
        "secure" => {
            talk.is_switching = true;
            server::secure(connection, b"go\n");
        }
        "secure-with" => {
            talk.is_switching = true;
            server::secure(connection, &bytes(rest));
        }
        "pieces" => rest
            .split('|')
            .for_each(|piece| server::send(connection, &bytes(piece))),
        "secure-and-rest" => {
            talk.is_switching = true;
            server::secure(connection, b"go\n");
            rest_for(number() as u64);
        }
        "receive-and-secure" => {
            server::receive(connection);
            rest_for(number() as u64);
            talk.is_switching = true;
            server::secure(connection, b"go\n");
        }
        "rest" => {
            rest_for(number() as u64);
            say(connection, "rested");
        }
        "listen" => {
            let heard = server::listen(connection, rest);
            say(connection, if heard { "listening" } else { "too many" });
        }
        "identified" => {
            server::identified(connection);
            say(connection, "known");
        }
        "step" => {
            let (name, input) = rest.split_once(' ').unwrap_or((rest, ""));
            steps.insert(server::step(name, input.as_bytes(), None), connection);
        }
        "mine" => {
            let (name, input) = rest.split_once(' ').unwrap_or((rest, ""));
            let step = server::step(name, input.as_bytes(), Some(connection));
            steps.insert(step, connection);
        }
        "login" => {
            let (name, password) = rest.split_once(' ').unwrap_or((rest, ""));
            server::sign_in(connection, name, password);
        }
        "give" => {
            talk.owed = number();
            owe(connection, talk);
        }
        "push" => server::send(connection, &vec![b'x'; number()]),
        "pushes" => (0..number()).for_each(|_| server::send(connection, &[b'x'; 1024])),
        "loop" => loop {
            std::hint::black_box(connection);
        },
        "knock" => loop {
            server::connect("", "", 0, None);
            server::wait(None);
        },
        "long-work" => {
            for _ in 0..number() {
                rest_for(100);
                (0..200_000).for_each(|step| {
                    std::hint::black_box(step);
                });
                server::breathe();
            }
            say(connection, "worked");
        }
        "crunch" => {
            (0..number()).for_each(|step| {
                std::hint::black_box(step);
            });
            say(connection, "crunched");
        }
        "GET" | "POST" => {
            steps.insert(server::step("browser", line.as_bytes(), None), connection);
        }
        "version" => say(connection, "one"),
        "eat" => {
            let mut kept = Vec::new();
            loop {
                kept.push(vec![1u8; MIB]);
                std::hint::black_box(&kept);
            }
        }
        "die" => panic!("told to die"),
        "reach" => say(connection, &format!("{:?}", listed())),
        "wide" => {
            let name = "x".repeat(number());
            steps.insert(server::step(&name, &[], None), connection);
        }
        "heavy" => {
            let input = vec![b'x'; number()];
            steps.insert(server::step("upper", &input, None), connection);
        }
        "flood" => loop {
            for _ in 0..1000 {
                server::sign_in(u64::MAX, "", "");
            }
            server::wait(Some(0));
        },
        "stay" => {
            talk.is_staying = true;
            say(connection, "staying");
        }
        "bye" => server::close(connection),
        _ if outward::obeyed(connection, word, rest) => {}
        _ => say(connection, "what?"),
    }
}

fn rest_for(milliseconds: u64) {
    wasip2::clocks::monotonic_clock::subscribe_duration(milliseconds * 1_000_000).block();
}

fn owe(connection: u64, talk: &mut Talk) {
    let now = talk.owed.min(32 * 1024);
    talk.owed -= now;
    if now > 0 {
        server::send(connection, &vec![b'y'; now]);
    }
}

export!(Part);
