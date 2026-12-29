use std::io::Write;
use std::sync::{Arc, Mutex};

use acloud_core::Cloud;
use acloud_core::testing::plugin_store;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;
use tracing::Dispatch;
use tracing::subscriber::NoSubscriber;
use tracing_subscriber::filter::LevelFilter;

use crate::component_http::fixtures::Fixture;
use crate::component_http::part_client::{Client, FIRST, PATIENCE, SCANNER, Site, WITHDRAWN};
use crate::component_http::part_tls::FAR;
use crate::component_http::parts_outgoing::{Far, HOST, LOOKUPS, connects, withdraw};

const KEY: &str = "correct horse battery";
const SENT: &str = "AGFubmEAY29ycmVjdCBob3JzZSBiYXR0ZXJ5";

struct Visitor(BufReader<TlsStream<TcpStream>>);

impl Visitor {
    async fn hear(&mut self) -> String {
        let mut line = String::new();
        let heard = tokio::time::timeout(PATIENCE, self.0.read_line(&mut line)).await;
        heard.expect("a line in time").expect("read");
        line.trim_end().to_owned()
    }

    async fn say(&mut self, line: &str) {
        let line = format!("{line}\r\n");
        self.0.write_all(line.as_bytes()).await.expect("written");
        self.0.flush().await.expect("flushed");
    }

    async fn rest(&mut self) -> String {
        let mut rest = Vec::new();
        let ended = tokio::time::timeout(WITHDRAWN, self.0.read_to_end(&mut rest)).await;
        assert!(ended.is_ok(), "the connection stays open");
        String::from_utf8_lossy(&rest).into_owned()
    }
}

async fn asked_for_the_key(client: &mut Client, far: &Far) -> Visitor {
    let port = far.port();
    client
        .say(&format!("connect delivery {HOST} {port} verified"))
        .await;
    let wire = TlsAcceptor::from(FAR.server.clone()).accept(far.visitor().await);
    let mut visitor = Visitor(BufReader::new(wire.await.expect("encrypted")));
    assert_eq!(client.hear().await.as_deref(), Some("opened 127.0.0.1"));
    visitor.say("* OK ready").await;
    assert_eq!(client.hear().await.as_deref(), Some("heard * OK ready"));
    client.say("pass a1 AUTHENTICATE PLAIN").await;
    assert_eq!(visitor.hear().await, "a1 AUTHENTICATE PLAIN");
    visitor.say("+").await;
    assert_eq!(client.hear().await.as_deref(), Some("heard +"));
    visitor
}

async fn keep(client: &mut Client, host: &str, port: u16) -> String {
    let words = format!("step keep box delivery@{host}:{port} {KEY}");
    client.ask(&words).await
}

#[derive(Clone, Default)]
struct Logs(Arc<Mutex<Vec<u8>>>);

impl Write for Logs {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut held = self.0.lock().expect("logs");
        held.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn an_app_signs_in_with_a_key_that_nobody_can_read_afterwards() {
    let logs = Logs::default();
    let writer = logs.clone();
    let seen = tracing_subscriber::fmt()
        .with_max_level(LevelFilter::DEBUG)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _listening = tracing::subscriber::set_default(seen);
    let _second_so_that_no_other_test_decides_for_the_first = Dispatch::new(NoSubscriber::new());
    let far = Far::open().await;
    let site = Site::reaching(connects(far.port(), "\"any\"")).await;
    let mut client = site.connect(FIRST).await;
    assert_eq!(keep(&mut client, HOST, far.port()).await, "step kept");
    let mut visitor = asked_for_the_key(&mut client, &far).await;

    client.say("sign-in box anna").await;

    assert_eq!(visitor.hear().await, SENT);
    assert_eq!(client.hear().await.as_deref(), Some("key Ok([])"));
    visitor.say("a1 NO try again").await;
    let answer = client.hear().await;
    assert_eq!(answer.as_deref(), Some("heard a1 NO try again"));
    let cloud = site.world.app.resolve::<Cloud>().await;
    let audit = plugin_store::audit_text(&cloud.db).await.expect("audit");
    let said = String::from_utf8_lossy(&logs.0.lock().expect("logs")).into_owned();
    let line = said
        .lines()
        .find(|line| line.contains("signs in with a kept key"));
    let line = line.expect("a line in the log");
    for part in ["key=box", "way=delivery"] {
        assert!(line.contains(part), "{line}");
    }
    assert!(!line.contains("anna"), "{line}");
    for trace in [KEY, SENT, "Y29ycmVjdCBob3JzZSBiYXR0ZXJ5"] {
        assert!(!said.contains(trace) && !audit.contains(trace));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_for_another_server_is_not_sent_to_one_with_the_same_address() {
    let far = Far::open().await;
    let site = Site::reaching(connects(far.port(), "\"any\"")).await;
    let mut client = site.connect(FIRST).await;
    let kept = keep(&mut client, "imap.far.test", far.port()).await;
    assert_eq!(kept, "step kept");
    let mut visitor = asked_for_the_key(&mut client, &far).await;

    let refused = client.ask("sign-in box anna").await;

    assert_eq!(refused, "key Err(\"missing\")");
    client.say("hang").await;
    assert_eq!(visitor.rest().await, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_withdrawn_right_takes_the_key_from_an_open_connection() {
    let far = Far::open().await;
    let port = far.port();
    let site = Site::reaching(connects(port, "\"any\"")).await;
    let mut client = site.connect(FIRST).await;
    assert_eq!(keep(&mut client, HOST, port).await, "step kept");
    let mut visitor = asked_for_the_key(&mut client, &far).await;

    withdraw(&site, "outbound-any", Some(&port.to_string())).await;
    client.say("sign-in box anna").await;

    assert_eq!(visitor.rest().await, "");
    let refused = keep(&mut site.connect(FIRST).await, HOST, port).await;
    assert!(refused.contains("belongs to a server"), "{refused}");
    let cloud = site.world.app.resolve::<Cloud>().await;
    let mut c = cloud.connection().await.expect("a connection");
    let releases = acloud_apps::releases(&mut c).await.expect("releases");
    let grant = json!({"plugin": SCANNER, "digest": releases[0].digest, "capability": "outbound-any",
        "resource": port.to_string(), "granted": true});
    site.send("PUT", "/admin/plugins/components/grants", grant)
        .await;
    let mut client = site.connect(FIRST).await;
    let mut visitor = asked_for_the_key(&mut client, &far).await;
    client.say("sign-in box anna").await;
    assert_eq!(visitor.hear().await, SENT);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_update_that_drops_only_the_server_sends_it_no_key_over_an_open_connection() {
    let far = Far::open().await;
    let site = Site::reaching(connects(far.port(), "\"any\"")).await;
    let _first = site.connect(FIRST).await;
    let mut client = site.connect(FIRST).await;
    let kept = keep(&mut client, HOST, far.port()).await;
    assert_eq!(kept, "step kept");
    let mut visitor = asked_for_the_key(&mut client, &far).await;
    let mut without = site.release("2.0.0", Fixture::Scanner);
    without.sections = site.sections(LOOKUPS);
    site.shelf.publish(&[without]);
    site.world.sync().await;

    site.world.take_offer(SCANNER).await;
    let answer = client.ask("sign-in box anna").await;

    assert!(!answer.starts_with("key Ok"), "{answer}");
    assert_eq!(visitor.rest().await, "");
    let again = format!("connect delivery {HOST} {} verified", far.port());
    let refused = tokio::time::timeout(PATIENCE, async {
        loop {
            let answer = site.connect(FIRST).await.ask(&again).await;
            assert!(answer.starts_with("not opened "), "{answer}");
            if !answer.contains("this part is ending") {
                return answer;
            }
        }
    });
    let refused = refused.await.expect("the new part answers");
    assert_eq!(refused, "not opened Failure::Denied");
}
