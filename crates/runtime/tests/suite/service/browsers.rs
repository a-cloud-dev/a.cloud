use std::{sync::Arc, time::Duration};

use acloud_runtime::ServiceLimits;
use tokio::{io::AsyncWriteExt, net::TcpStream};
use tokio_rustls::{TlsConnector, rustls::ClientConfig};

use super::house::{Client, House, PATIENCE};

const PAUSE: Duration = Duration::from_millis(50);
const REQUEST: &[u8] = b"GET / HTTP/1.1\r\nHost: cloud\r\nCookie: session=secret\r\n\r\n";

fn offering(house: &House, protocols: &[&str]) -> TlsConnector {
    let mut config = ClientConfig::clone(&house.certificate.client);
    config.alpn_protocols = protocols
        .iter()
        .map(|name| name.as_bytes().to_vec())
        .collect();
    TlsConnector::from(Arc::new(config))
}

async fn is_greeted(house: &House, protocols: &[&str], plain: TcpStream) -> bool {
    let name = "localhost".try_into().unwrap();
    let shaking = offering(house, protocols).connect(name, plain);
    let Ok(secured) = tokio::time::timeout(PATIENCE, shaking).await.unwrap() else {
        return false;
    };
    let mut client = Client::new(secured);
    client.still_answers("echo there").await
}

async fn secure_port(house: &House) -> TcpStream {
    house.enter().await;
    TcpStream::connect(house.service.addresses()[1])
        .await
        .unwrap()
}

async fn switched(house: &House) -> TcpStream {
    let mut client = house.enter().await;
    assert_eq!(client.ask("secure").await, "go");
    client.into_inner()
}

pub fn has_heard_a_browser(house: &House) -> bool {
    let asked = house.host.asked.lock().unwrap();
    asked.iter().any(|step| step == "browser")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_offers_to_speak_http_gets_no_encryption() {
    let house = House::open(ServiceLimits::default()).await;
    let browsers: [&[&str]; 6] = [
        &["h2", "http/1.1"],
        &["http/1.1"],
        &["http/1.0"],
        &["h3"],
        &["imap", "h2"],
        &["h2c"],
    ];
    for protocols in browsers {
        let at_once = secure_port(&house).await;
        assert!(
            !is_greeted(&house, protocols, at_once).await,
            "{protocols:?}"
        );
        let later = switched(&house).await;
        assert!(!is_greeted(&house, protocols, later).await, "{protocols:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_of_a_protocol_of_its_own_gets_encryption() {
    let house = House::open(ServiceLimits::default()).await;
    let others: [&[&str]; 3] = [&[], &["imap"], &["acme-chat/2"]];
    for protocols in others {
        let at_once = secure_port(&house).await;
        assert!(
            is_greeted(&house, protocols, at_once).await,
            "{protocols:?}"
        );
        let later = switched(&house).await;
        assert!(is_greeted(&house, protocols, later).await, "{protocols:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_browser_on_a_plain_port_is_closed_before_the_part_hears_it() {
    let house = House::open(ServiceLimits::default()).await;
    let requests: [&[u8]; 3] = [
        REQUEST,
        b"POST /login HTTP/1.1\r\nCookie: session=secret\r\n\r\n",
        b"OPTIONS /x HTTP/1.1\r\nHost: cloud\r\n\r\n",
    ];
    for request in requests {
        let mut client = house.enter().await;
        client.send(request).await;
        assert!(client.is_closed_within(PATIENCE).await);
    }
    assert!(!has_heard_a_browser(&house));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_comes_in_pieces_is_noticed_too() {
    let house = House::open(ServiceLimits::default()).await;
    for first in 1..6 {
        let mut client = house.enter().await;
        for piece in [&REQUEST[..1], &REQUEST[1..first], &REQUEST[first..]] {
            client.send(piece).await;
            tokio::time::sleep(PAUSE).await;
        }
        assert!(client.is_closed_within(PATIENCE).await, "{first}");
    }
    assert!(!has_heard_a_browser(&house));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_browser_that_starts_to_encrypt_on_a_plain_port_is_closed() {
    let house = House::open(ServiceLimits::default()).await;
    let plain = house.dial().await;
    assert!(!is_greeted(&house, &["h2", "http/1.1"], plain).await);
    let mut client = house.enter().await;
    client.send(&[0x16, 0x03, 0x01, 0x00, 0x2a, b'\n']).await;
    assert!(client.is_closed_within(PATIENCE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_protocol_that_only_begins_like_a_request_reaches_the_part() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    assert_eq!(client.ask("OPTIONS sip:room SIP/2.0").await, "what?");
    let mut client = house.enter().await;
    let mut stream = client.into_inner();
    stream.write_all(b"PO").await.unwrap();
    tokio::time::sleep(PAUSE).await;
    client = Client::new(stream);
    assert_eq!(client.ask("LL").await, "what?");
    assert_eq!(
        client.ask("GET /later").await,
        "refused no step is called browser"
    );
}
