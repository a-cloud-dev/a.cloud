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
    let visitor = encrypted(house, far.visitor().await).await.unwrap();
    assert_eq!(client.hear().await, "opened 127.0.0.1");
    (client, visitor)
}

async fn ask_plain<A, B>(client: &mut Client<A>, visitor: &mut Client<B>)
where
    A: AsyncRead + AsyncWrite + Unpin,
    B: AsyncRead + AsyncWrite + Unpin,
{
    client.say("pass a1 AUTHENTICATE PLAIN").await;
    assert_eq!(visitor.hear().await, "a1 AUTHENTICATE PLAIN");
    visitor.say("+ ").await;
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
    visitor.say("a1 OK welcome").await;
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
    let visitor = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");
    client.say("encrypt verified").await;
    let mut visitor = encrypted(&house, visitor).await.unwrap();
    assert_eq!(client.hear().await, "secured");

    for (said, answer) in [
        ("AUTH LOGIN", "334 VXNlcm5hbWU6"),
        ("YW5uYQ==", "334 UGFzc3dvcmQ6"),
    ] {
        client.say(&format!("pass {said}")).await;
        assert_eq!(visitor.hear().await, said);
        visitor.say(answer).await;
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
    visitor.say("a1 NO").await;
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
    ask_plain(&mut client, &mut plain).await;
    assert_eq!(client.ask("sign-in box anna").await, INVALID);
    client.say("hang").await;
    assert_eq!(client.hear().await, "gone closed");

    client.say("connect out localhost 993 any").await;
    let mut unproven = encrypted(&house, far.visitor().await).await.unwrap();
    assert_eq!(client.hear().await, "opened 127.0.0.1");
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

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_repeats_the_key_is_cut_off_before_the_part_hears_it() {
    for told in [SENT, KEY] {
        let house = house().await;
        let (mut client, mut visitor) = verified(&house).await;
        ask_plain(&mut client, &mut visitor).await;
        client.say("sign-in box anna").await;
        assert_eq!(visitor.hear().await, SENT);
        assert_eq!(client.hear().await, "key Ok([])");

        let (one, two) = told.split_at(9);
        visitor.send(format!("a1 BAD {one}").as_bytes()).await;
        assert_eq!(client.hear().await, "heard a1 BAD");
        visitor.send(format!("{two}\r\n").as_bytes()).await;

        let gone = client.hear().await;
        assert_eq!(gone, "gone the other side repeated the key");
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
    while !is_asked() {
        tokio::task::yield_now().await;
    }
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
