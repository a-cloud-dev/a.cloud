use acloud_runtime::ServiceLimits;
use tokio::net::TcpStream;

use super::{
    browsers::has_heard_a_browser,
    house::{Client, House, PATIENCE},
};

const REQUEST: &[u8] = b"GET / HTTP/1.1\r\nHost: cloud\r\nCookie: session=secret\r\n\r\n";

const ANSWERS: [&str; 12] = [
    "HTTP/1.1 200 OK^^<script></script>",
    "http/1.1 200 ok^^",
    "HTTP 200 OK^^",
    "ICY 200 OK^^",
    "icy 200 OK^^",
    "xxxxHTTP/1.1 200 OK^^",
    "220 HTTP/1.1 200 OK^^",
    "^^^^^^^^^^HTTP/1.1 200 OK^^",
    "^|^|H|T|T|P/1.1 200 OK^^",
    "xx|ht|tp/1.1 200 OK^^",
    "xxxxxHTTP/1.1 200 OK^^",
    "xxxxxxxxxxxxxxxxICY 200 OK^^",
];

const GREETINGS: [&str; 8] = [
    "220 mail.example.org ESMTP ready^",
    "220-Welcome to files^220 ready^",
    "* OK IMAP4rev1 ready^",
    "+OK ready^",
    "SSH-2.0-acme_1^",
    "2|2|0| |mail ready^",
    "^^220 ready^",
    "*| OK^",
];

fn is_an_answer(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    ["http/1.1 200", "http 200", "icy 200"]
        .iter()
        .any(|found| text.contains(found))
}

#[tokio::test(flavor = "multi_thread")]
async fn no_answer_of_the_web_leaves_a_plain_port() {
    let house = House::open(ServiceLimits::default()).await;
    for answer in ANSWERS {
        let mut client = house.enter_mute().await;
        client.say(&format!("pieces {answer}")).await;
        let heard = client.rest().await;
        assert!(!is_an_answer(&heard), "{answer:?} left as {heard:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_leaves_of_a_start_that_turns_into_an_answer() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter_mute().await;
    client.say("pieces xxxxx|HT|TP/1.1 200 OK^^").await;
    assert!(client.rest().await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn no_answer_of_the_web_is_the_last_word_before_encryption() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter_mute().await;
    client.say("secure-with HTTP/1.1 200 OK^^").await;
    assert!(client.rest().await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn no_answer_of_the_web_leaves_an_encrypted_port() {
    let house = House::open(ServiceLimits::default()).await;
    house.enter().await;
    let at_once = TcpStream::connect(house.service.addresses()[3])
        .await
        .unwrap();
    let mut client = house.encrypt(at_once).await;
    client.say("pieces HTTP/1.1 200 OK^^").await;
    assert!(!is_an_answer(&client.rest().await));

    let mut plain = house.enter().await;
    assert_eq!(plain.ask("secure").await, "go");
    let mut later = house.encrypt(plain.into_inner()).await;
    later.say("pieces HTTP/1.1 200 OK^^").await;
    assert!(!is_an_answer(&later.rest().await));
}

#[tokio::test(flavor = "multi_thread")]
async fn greetings_of_other_protocols_go_through() {
    let house = House::open(ServiceLimits::default()).await;
    for greeting in GREETINGS {
        let mut client = house.enter_mute().await;
        client.say(&format!("pieces {greeting}")).await;
        let sent = greeting.replace('|', "").replace('^', "\r\n");
        assert_eq!(client.take(sent.len()).await, sent.as_bytes(), "{greeting}");
        client.say("echo and much later HTTP/1.1 comes").await;
        assert_eq!(client.hear().await, "and much later HTTP/1.1 comes");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_inside_encryption_is_closed_before_the_part_hears_it() {
    let house = House::open(ServiceLimits::default()).await;
    let mut at_once = house.enter_encrypted().await;
    at_once.send(REQUEST).await;
    assert!(at_once.is_closed_within(PATIENCE).await);

    let mut plain = house.enter().await;
    assert_eq!(plain.ask("secure").await, "go");
    let mut later: Client<_> = house.encrypt(plain.into_inner()).await;
    later.send(REQUEST).await;
    assert!(later.is_closed_within(PATIENCE).await);
    assert!(!has_heard_a_browser(&house));
}
