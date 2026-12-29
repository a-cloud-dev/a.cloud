use acloud_runtime::ServiceLimits;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
};

use super::{
    house::{Client, House},
    outward::{Far, SOON, encrypted},
};

const KEY: &str = "correct horse battery";
const SENT: &str = "AGFubmEAY29ycmVjdCBob3JzZSBiYXR0ZXJ5";
const INVALID: &str = "key Err(\"invalid\")";

async fn house() -> House {
    let house = House::open(ServiceLimits::default()).await;
    let kept = ("box".to_owned(), "localhost".to_owned());
    house.host.keys.lock().unwrap().insert(kept, KEY.to_owned());
    house
}

async fn verified(
    house: &House,
) -> (
    Client<TcpStream>,
    Client<impl AsyncRead + AsyncWrite + Unpin + use<>>,
) {
    let far = Far::of(house, "localhost").await;
    let mut client = house.enter().await;
    client.say("connect out localhost 993 verified").await;
    let mut visitor = encrypted(house, far.visitor().await).await.unwrap();
    assert_eq!(client.hear().await, "opened 127.0.0.1");
    greet(&mut client, &mut visitor).await;
    (client, visitor)
}

async fn greet<A, B>(client: &mut Client<A>, visitor: &mut Client<B>)
where
    A: AsyncRead + AsyncWrite + Unpin,
    B: AsyncRead + AsyncWrite + Unpin,
{
    visitor.tell("* OK ready").await;
    assert_eq!(client.hear().await, "heard * OK ready");
}

async fn ask_plain<A, B>(client: &mut Client<A>, visitor: &mut Client<B>)
where
    A: AsyncRead + AsyncWrite + Unpin,
    B: AsyncRead + AsyncWrite + Unpin,
{
    client.say("pass a1 AUTHENTICATE PLAIN").await;
    assert_eq!(visitor.hear().await, "a1 AUTHENTICATE PLAIN");
    visitor.tell("+ ").await;
    assert_eq!(client.hear().await, "heard +");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_signs_in_with_a_key_it_never_sees() {
    let house = house().await;
    let (mut client, mut visitor) = verified(&house).await;
    ask_plain(&mut client, &mut visitor).await;

    client.say("sign-in box anna").await;

    assert_eq!(visitor.hear().await, SENT);
    assert_eq!(client.hear().await, "key Ok([])");
    visitor.tell("a1 OK welcome").await;
    assert_eq!(client.hear().await, "heard a1 OK welcome");
    client.say("pass a2 LIST").await;
    assert_eq!(visitor.hear().await, "a2 LIST");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_goes_out_after_a_switch_to_encryption_and_as_the_second_answer() {
    let house = house().await;
    let far = Far::of(&house, "localhost").await;
    let mut client = house.enter().await;
    client.say("connect out localhost 587").await;
    let mut visitor = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");
    visitor.tell("220 mx").await;
    assert_eq!(client.hear().await, "heard 220 mx");
    client.say("pass STARTTLS").await;
    assert_eq!(visitor.hear().await, "STARTTLS");
    visitor.tell("220 go").await;
    assert_eq!(client.hear().await, "heard 220 go");
    client.say("encrypt verified").await;
    let mut visitor = encrypted(&house, visitor).await.unwrap();
    assert_eq!(client.hear().await, "secured");

    for (said, answer) in [
        ("AUTH LOGIN", "334 VXNlcm5hbWU6"),
        ("YW5uYQ==", "334 UGFzc3dvcmQ6"),
    ] {
        client.say(&format!("pass {said}")).await;
        assert_eq!(visitor.hear().await, said);
        visitor.tell(answer).await;
        assert_eq!(client.hear().await, format!("heard {answer}"));
    }
    client.say("sign-in box").await;

    assert_eq!(visitor.hear().await, "Y29ycmVjdCBob3JzZSBiYXR0ZXJ5");
    assert_eq!(client.hear().await, "key Ok([])");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_goes_out_once_and_only_as_the_answer_of_a_sign_in() {
    let house = house().await;
    let (mut client, mut visitor) = verified(&house).await;
    assert_eq!(client.ask("sign-in box anna").await, INVALID);
    ask_plain(&mut client, &mut visitor).await;
    assert_eq!(client.ask("sign-in box").await, INVALID);
    client.say("sign-in box anna").await;
    assert_eq!(visitor.hear().await, SENT);
    assert_eq!(client.hear().await, "key Ok([])");
    visitor.tell("a1 NO").await;
    assert_eq!(client.hear().await, "heard a1 NO");

    ask_plain(&mut client, &mut visitor).await;

    assert_eq!(client.ask("sign-in box anna").await, INVALID);
    let asked = house.host.asked.lock().unwrap().clone();
    let keys = asked.iter().filter(|one| one.starts_with("key ")).count();
    assert_eq!(keys, 1, "{asked:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_never_leaves_over_an_unproven_connection_or_to_a_visitor() {
    let house = house().await;
    let far = Far::of(&house, "localhost").await;
    let mut client = house.enter().await;
    client.say("connect out localhost 143").await;
    let mut plain = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");
    greet(&mut client, &mut plain).await;
    ask_plain(&mut client, &mut plain).await;
    assert_eq!(client.ask("sign-in box anna").await, INVALID);
    client.say("hang").await;
    assert_eq!(client.hear().await, "gone closed");

    client.say("connect out localhost 993 any").await;
    let mut unproven = encrypted(&house, far.visitor().await).await.unwrap();
    assert_eq!(client.hear().await, "opened 127.0.0.1");
    greet(&mut client, &mut unproven).await;
    ask_plain(&mut client, &mut unproven).await;

    assert_eq!(client.ask("sign-in box anna").await, INVALID);
    assert_eq!(client.ask("sign-in-here box").await, INVALID);
    let asked = house.host.asked.lock().unwrap().clone();
    assert!(
        !asked.iter().any(|one| one.starts_with("key ")),
        "{asked:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_that_is_not_there_is_told_apart_from_one_that_cannot_be_read() {
    let house = house().await;
    let (mut client, mut visitor) = verified(&house).await;
    ask_plain(&mut client, &mut visitor).await;

    let missing = client.ask("sign-in other anna").await;
    let lost = client.ask("sign-in lost anna").await;
    let long = client
        .ask(&format!("sign-in {} anna", "n".repeat(65)))
        .await;

    assert_eq!(missing, "key Err(\"missing\")");
    assert_eq!(lost, "key Err(\"the key cannot be read right now\")");
    assert_eq!(long, INVALID);
    client.say("sign-in box anna").await;
    assert_eq!(visitor.hear().await, SENT);
}

async fn learned_by_guessing<A, B>(client: &mut Client<A>, visitor: &mut Client<B>) -> String
where
    A: AsyncRead + AsyncWrite + Unpin,
    B: AsyncRead + AsyncWrite + Unpin,
{
    let mut learned = String::new();
    for _ in 0..3 {
        for letter in 'a'..='z' {
            let guess = format!("a1 OK {learned}{letter}");
            visitor.send(guess.as_bytes()).await;
            if client.hear().await != format!("heard {guess}") {
                learned.push(letter);
                break;
            }
        }
    }
    learned
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_learns_nothing_of_a_key_from_what_it_makes_the_server_repeat() {
    let house = house().await;
    let (mut client, mut visitor) = verified(&house).await;
    ask_plain(&mut client, &mut visitor).await;
    client.say("sign-in box anna").await;
    assert_eq!(visitor.hear().await, SENT);
    assert_eq!(client.hear().await, "key Ok([])");

    assert_eq!(learned_by_guessing(&mut client, &mut visitor).await, "");

    for guess in [KEY, SENT, "correct horse batterz"] {
        visitor.tell(&format!("a1 NO {guess}")).await;
        assert_eq!(client.hear().await, format!("heard a1 NO {guess}"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_withdrawn_connection_answers_what_was_asked_of_it() {
    let house = house().await;
    let (mut client, mut visitor) = verified(&house).await;
    ask_plain(&mut client, &mut visitor).await;

    client.say("sign-in slow anna").await;
    let is_asked = || {
        house
            .host
            .asked
            .lock()
            .unwrap()
            .contains(&"key slow".to_owned())
    };
    let asking = async {
        while !is_asked() {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(SOON, asking).await.expect("asked");
    for audience in house.service.audiences() {
        let guests = audience.guests().iter();
        guests
            .filter(|one| one.target.is_some())
            .for_each(|one| audience.cut(one));
    }

    assert!(visitor.is_closed_within(SOON).await);
    let answer = client.hear().await;
    assert_eq!(answer, "key Err(\"the connection has ended\")");
    assert_eq!(client.hear().await, "gone closed by the server");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_of_an_earlier_command_gets_no_key() {
    let house = house().await;
    let far = Far::of(&house, "localhost").await;
    let mut client = house.enter().await;
    client.say("connect out localhost 465 verified").await;
    let mut visitor = encrypted(&house, far.visitor().await).await.unwrap();
    assert_eq!(client.hear().await, "opened 127.0.0.1");

    client.say("pass AUTH PLAIN").await;
    assert_eq!(visitor.hear().await, "AUTH PLAIN");
    visitor.tell("220 mx").await;
    assert_eq!(client.hear().await, "heard 220 mx");
    client.say("pass AUTH PLAIN").await;
    assert_eq!(visitor.hear().await, "AUTH PLAIN");
    visitor.tell("334 ").await;
    assert_eq!(client.hear().await, "heard 334");

    assert_eq!(client.ask("sign-in box anna").await, INVALID);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_user_name_that_is_too_long_is_refused_before_it_waits() {
    let house = house().await;
    let (mut client, mut visitor) = verified(&house).await;
    ask_plain(&mut client, &mut visitor).await;
    client.say("sign-in slow anna").await;

    let long = format!("sign-in box {}", "a".repeat(321));
    let answer = tokio::time::timeout(SOON, client.ask(&long)).await;

    assert_eq!(answer.expect("an answer at once"), INVALID);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_that_asked_for_wrong_keys_gets_none_any_more() {
    let house = house().await;
    let (mut client, mut visitor) = verified(&house).await;
    ask_plain(&mut client, &mut visitor).await;

    for _ in 0..3 {
        let missing = client.ask("sign-in other anna").await;
        assert_eq!(missing, "key Err(\"missing\")");
    }

    assert_eq!(client.ask("sign-in box anna").await, INVALID);
    let asked = house.host.asked.lock().unwrap().clone();
    let keys = asked.iter().filter(|one| one.starts_with("key ")).count();
    assert_eq!(keys, 3, "{asked:?}");
}
