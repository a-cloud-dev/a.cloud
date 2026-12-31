use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use acloud_outbound::{Client, Policy, Settings};
use acloud_plugins::{
    FetchIndexResult, PluginError, RegistryClient, RegistryToken, TokenFault, sign_bytes,
    verify_signature,
};
use ed25519_dalek::SigningKey;

const TOKEN: &str = "read-me-7";

type Tested = Result<(), Box<dyn std::error::Error>>;
type Answers = BTreeMap<String, (u16, String, Vec<u8>)>;
type Call = (String, Option<String>);

struct Host {
    url: String,
    answers: Arc<Mutex<Answers>>,
    heard: Arc<Mutex<Vec<Call>>>,
}

fn answer(mut stream: TcpStream, answers: &Mutex<Answers>) -> Option<Call> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).ok()? == 1 {
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).ok()?;
    let path = head.split(' ').nth(1)?.to_owned();
    let token = head.lines().find_map(|line| {
        let (name, value) = line.split_once(": ")?;
        name.eq_ignore_ascii_case("authorization")
            .then(|| value.to_owned())
    });
    let known = answers.lock().ok()?.get(&path).cloned();
    let (status, location, body) = known.unwrap_or((404, String::new(), Vec::new()));
    let extra = if location.is_empty() {
        location
    } else {
        format!("location: {location}\r\n")
    };
    let head = format!(
        "HTTP/1.1 {status} x\r\ncontent-length: {}\r\nconnection: close\r\n{extra}\r\n",
        body.len()
    );
    stream.write_all(&[head.into_bytes(), body].concat()).ok()?;
    Some((path, token))
}

impl Host {
    fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}", listener.local_addr()?);
        let answers = Arc::new(Mutex::new(Answers::new()));
        let heard = Arc::new(Mutex::new(Vec::new()));
        let (known, notes) = (answers.clone(), heard.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if let (Some(call), Ok(mut notes)) = (answer(stream, &known), notes.lock()) {
                    notes.push(call);
                }
            }
        });
        Ok(Self {
            url,
            answers,
            heard,
        })
    }

    fn put(&self, path: &str, status: u16, location: &str, body: &[u8]) {
        if let Ok(mut answers) = self.answers.lock() {
            answers.insert(
                path.to_owned(),
                (status, location.to_owned(), body.to_vec()),
            );
        }
    }

    fn at(&self, path: &str) -> String {
        format!("{}{path}", self.url)
    }

    fn heard(&self) -> Vec<(String, bool)> {
        let bearer = format!("Bearer {TOKEN}");
        self.heard.lock().map_or_else(
            |_| Vec::new(),
            |calls| {
                calls
                    .iter()
                    .map(|(path, token)| (path.clone(), token.as_deref() == Some(&bearer)))
                    .collect()
            },
        )
    }

    fn was_told_nothing(&self) -> bool {
        self.heard
            .lock()
            .is_ok_and(|calls| calls.iter().all(|(_, token)| token.is_none()))
    }
}

fn outgoing() -> Result<Client, Box<dyn std::error::Error>> {
    Ok(Policy::chosen_by_an_administrator().client(Settings::default())?)
}

fn reader(token_of: &str) -> Result<RegistryClient, Box<dyn std::error::Error>> {
    let token = RegistryToken::new(token_of, TOKEN)?;
    Ok(RegistryClient::new(outgoing()?, outgoing()?).carrying(Some(token)))
}

#[tokio::test]
async fn the_registry_gets_the_token_for_its_index_its_signature_and_its_packages() -> Tested {
    let home = Host::open()?;
    let signer = SigningKey::from_bytes(&[42; 32]);
    let key = hex::encode(signer.verifying_key().to_bytes());
    let index = br#"{"packages":[]}"#;
    let signature = sign_bytes(index, &signer);
    verify_signature(index, &key, &signature)?;
    home.put("/index.json", 200, "", index);
    home.put("/index.json.sig", 200, "", signature.as_bytes());
    home.put("/a.acpkg", 200, "", b"package");
    let address = home.at("/index.json");
    let client = reader(&address)?;

    client.fetch_index_if_changed(&address, &key, None).await?;
    client
        .download_package(&address, &home.at("/a.acpkg"))
        .await?;

    let expected = ["/index.json", "/index.json.sig", "/a.acpkg"].map(|at| (at.to_owned(), true));
    assert_eq!(home.heard(), expected);
    Ok(())
}

#[tokio::test]
async fn another_host_port_or_scheme_never_gets_the_token() -> Tested {
    let (home, other) = (Host::open()?, Host::open()?);
    other.put("/a.acpkg", 200, "", b"package");
    let address = home.at("/index.json");
    let client = reader(&address)?;
    let same_port_other_name = other.at("/a.acpkg").replace("127.0.0.1", "localhost");

    client
        .download_package(&address, &other.at("/a.acpkg"))
        .await?;
    client
        .download_package(&address, &same_port_other_name)
        .await?;
    for bound_to in [
        address.replace("127.0.0.1", "localhost"),
        address.replace("http://", "https://"),
    ] {
        home.put("/b.acpkg", 200, "", b"package");
        reader(&bound_to)?
            .download_package(&address, &home.at("/b.acpkg"))
            .await?;
    }

    assert_eq!(other.heard().len(), 2);
    assert_eq!(home.heard().len(), 2);
    assert!(other.was_told_nothing() && home.was_told_nothing());
    Ok(())
}

#[tokio::test]
async fn nobody_gets_the_token_after_a_redirect_not_even_the_registry() -> Tested {
    let (home, other) = (Host::open()?, Host::open()?);
    home.put("/away", 302, &other.at("/a.acpkg"), b"");
    home.put("/round", 302, &other.at("/back"), b"");
    home.put("/near", 302, "/a.acpkg", b"");
    home.put("/a.acpkg", 200, "", b"package");
    other.put("/back", 302, &home.at("/a.acpkg"), b"");
    other.put("/a.acpkg", 200, "", b"package");
    let address = home.at("/index.json");
    let client = reader(&address)?;

    for start in ["/away", "/round", "/near"] {
        client.download_package(&address, &home.at(start)).await?;
    }

    assert_eq!(other.heard().len(), 2);
    assert!(other.was_told_nothing());
    let expected = [
        ("/away", true),
        ("/round", true),
        ("/a.acpkg", false),
        ("/near", true),
        ("/a.acpkg", false),
    ]
    .map(|(path, is_told)| (path.to_owned(), is_told));
    assert_eq!(home.heard(), expected);
    Ok(())
}

#[tokio::test]
async fn a_refusal_says_what_is_wrong_and_never_the_token() -> Tested {
    let home = Host::open()?;
    let address = home.at("/index.json");
    let told = reader(&address)?;
    let silent = RegistryClient::new(outgoing()?, outgoing()?);
    for (status, with, without) in [
        (401, Some(TokenFault::Refused), Some(TokenFault::Needed)),
        (403, Some(TokenFault::Forbidden), None),
        (404, Some(TokenFault::Unseen), None),
        (500, None, None),
    ] {
        home.put("/a.acpkg", status, "", b"");
        for (client, expected) in [(&told, with), (&silent, without)] {
            let answer = client
                .download_package(&address, &home.at("/a.acpkg"))
                .await;
            let error = answer.err().ok_or("it was let through")?;
            let said = format!("{error} {error:?} {client:?}");
            assert!(!said.contains(TOKEN), "{said}");
            match (&error, expected) {
                (PluginError::Token(fault), Some(expected)) => assert_eq!(*fault, expected),
                (_, None) => assert!(said.contains(&format!("HTTP {status}")), "{said}"),
                (_, Some(expected)) => return Err(format!("{said} is not {expected}").into()),
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn an_answer_that_nothing_changed_counts_only_when_it_was_asked_for() -> Tested {
    let home = Host::open()?;
    home.put("/index.json", 304, "", b"");
    let address = home.at("/index.json");
    let key = hex::encode(SigningKey::from_bytes(&[42; 32]).verifying_key().to_bytes());
    let client = reader(&address)?;

    for etag in [None, Some(""), Some(" ")] {
        let answer = client.fetch_index_if_changed(&address, &key, etag).await;
        assert!(answer.is_err(), "{etag:?}");
    }
    let known = client.fetch_index_if_changed(&address, &key, Some("seen"));
    assert!(matches!(known.await?, FetchIndexResult::NotModified));
    Ok(())
}
