use std::net::IpAddr;
use std::time::Duration;

use acloud_platform::Outward;
use acloud_platform::testing::rdata::{A, MX};
use acloud_platform::testing::{Name, RData, RecordType, resolver_of};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::component_http::clock::{A_LONG_STALL, mute, stall};
use crate::component_http::fixtures::Fixture;
use crate::component_http::part_client::{
    Client, FIRST, PATIENCE, SCANNER, SCOPES, SECOND, Site, WITHDRAWN,
};
use crate::component_http::part_tls::FAR;
use crate::component_http::store_world::{Shelf, release};
use crate::component_http::world::World;

pub const HOST: &str = "mx.far.test";
const PORT: &str = "[[ports]]\nname = \"talk\"\nport = 7400\nencryption = \"always\"\n";
pub const LOOKUPS: &str = "[lookups]\nwhy = { en = \"Finds the server of a recipient\" }\n";

fn zone(asked: &str, kind: RecordType) -> Option<Vec<RData>> {
    Some(match (asked, kind) {
        ("mx.far.test.", RecordType::A) => vec![RData::A(A([127, 0, 0, 1].into()))],
        ("inside.test.", RecordType::A) => vec![RData::A(A([10, 0, 0, 5].into()))],
        ("far.test.", RecordType::MX) => {
            let host = Name::from_ascii("mx.far.test.").ok()?;
            vec![RData::MX(MX::new(10, host))]
        }
        _ => Vec::new(),
    })
}

pub async fn outward() -> Outward {
    let is_this_machine: fn(IpAddr) -> bool = |address| address.is_loopback();
    Outward::new(resolver_of(zone).await, is_this_machine).trusting(FAR.trusting.clone())
}

pub struct Far(TcpListener);

impl Far {
    pub async fn open() -> Self {
        Self(TcpListener::bind((FIRST, 0)).await.expect("bind"))
    }

    pub fn port(&self) -> u16 {
        self.0.local_addr().expect("address").port()
    }

    pub async fn visitor(&self) -> TcpStream {
        let visitor = tokio::time::timeout(PATIENCE, self.0.accept()).await;
        visitor.expect("a visitor").expect("accepted").0
    }

    async fn is_left_alone(&self) -> bool {
        let short = Duration::from_millis(300);
        tokio::time::timeout(short, self.0.accept()).await.is_err()
    }
}

pub fn connects(port: u16, hosts: &str) -> &'static str {
    format!(
        "[connects.delivery]\nports = [{port}]\nhosts = {hosts}\n\
         why = {{ en = \"Delivers letters\" }}\n{LOOKUPS}"
    )
    .leak()
}

pub async fn withdraw(site: &Site, capability: &str, resource: Option<&str>) {
    let grant = json!({"plugin": SCANNER, "capability": capability, "resource": resource,
        "granted": false});
    site.send("PUT", "/admin/plugins/components/grants", grant)
        .await;
}

async fn is_hung_up(mut visitor: TcpStream) -> bool {
    let mut rest = Vec::new();
    tokio::time::timeout(WITHDRAWN, visitor.read_to_end(&mut rest))
        .await
        .is_ok()
}

fn view<'a>(offer: &'a Value, capability: &str) -> &'a Value {
    let views = offer["permissions"].as_array().expect("permissions");
    let is_it = |view: &&Value| view["permission"]["capability"] == capability;
    views.iter().find(is_it).expect("it is asked for")
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_finds_a_server_and_talks_to_it() {
    let far = Far::open().await;
    let site = Site::reaching(connects(far.port(), "\"any\"")).await;
    let mut client = site.connect(FIRST).await;

    let found = client.ask("find mx far.test").await;
    assert!(found.contains(HOST), "{found}");
    let port = far.port();
    client.say(&format!("connect delivery {HOST} {port}")).await;
    let mut visitor = far.visitor().await;
    assert_eq!(client.hear().await.as_deref(), Some("opened 127.0.0.1"));
    visitor.write_all(b"220 far\n").await.expect("written");

    assert_eq!(client.hear().await.as_deref(), Some("heard 220 far"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_reaches_only_the_port_the_name_and_the_servers_it_was_allowed() {
    let far = Far::open().await;
    let port = far.port();
    let site = Site::reaching(connects(port, "[\"*.far.test\", \"inside.test\"]")).await;
    let mut client = site.connect(FIRST).await;

    for asked in [
        format!("connect delivery {HOST} {}", port ^ 1),
        format!("connect relay {HOST} {port}"),
        format!("connect delivery far.test {port}"),
    ] {
        let answer = client.ask(&asked).await;
        assert_eq!(answer, "not opened Failure::Denied", "{asked}");
    }
    for asked in ["inside.test", "nothing.far.test"] {
        let asked = format!("connect delivery {asked} {port}");
        assert_eq!(client.ask(&asked).await, "not opened Failure::Missing");
    }

    assert!(far.is_left_alone().await);
    client.say(&format!("connect delivery {HOST} {port}")).await;
    let _visitor = far.visitor().await;
    assert_eq!(client.hear().await.as_deref(), Some("opened 127.0.0.1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_withdrawn_right_ends_what_is_open_on_every_node_and_opens_nothing_more() {
    let far = Far::open().await;
    let port = far.port();
    let site = Site::reaching(connects(port, "\"any\"")).await;
    let _second = site.second_node().await;
    let asked = format!("connect delivery {HOST} {port}");
    let mut clients = Vec::new();
    let mut visitors = Vec::new();
    for node in [FIRST, SECOND] {
        let mut client = site.connect(node).await;
        client.say(&asked).await;
        visitors.push(far.visitor().await);
        assert_eq!(client.hear().await.as_deref(), Some("opened 127.0.0.1"));
        clients.push(client);
    }

    withdraw(&site, "outbound-any", Some(&port.to_string())).await;

    let ended = futures_util::future::join_all(visitors.into_iter().map(is_hung_up)).await;
    assert_eq!(ended, [true, true]);
    for client in &mut clients {
        let gone = client.hear().await.expect("the part goes on");
        assert!(gone.starts_with("gone "), "{gone}");
        assert_eq!(client.ask(&asked).await, "not opened Failure::Denied");
    }
    assert!(far.is_left_alone().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_network_the_administrator_refuses_is_cut_off_and_stays_so() {
    let far = Far::open().await;
    let site = Site::reaching(connects(far.port(), "\"any\"")).await;
    let asked = format!("connect delivery {HOST} {}", far.port());
    let mut client = site.connect(FIRST).await;
    client.say(&asked).await;
    let visitor = far.visitor().await;
    assert_eq!(client.hear().await.as_deref(), Some("opened 127.0.0.1"));

    let refused = json!({"refused": ["127.0.0.0/8"]});
    site.send("PUT", "/admin/network/refused", refused).await;

    assert!(is_hung_up(visitor).await);
    let gone = client.hear().await.expect("the part goes on");
    assert!(gone.starts_with("gone "), "{gone}");
    assert_eq!(client.ask(&asked).await, "not opened Failure::Missing");
    assert!(far.is_left_alone().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_that_is_replaced_keeps_its_connections_and_opens_no_more() {
    let far = Far::open().await;
    let site = Site::reaching(connects(far.port(), "\"any\"")).await;
    let asked = format!("connect delivery {HOST} {}", far.port());
    let _first = site.connect(FIRST).await;
    let mut old = site.connect(FIRST).await;
    old.say(&asked).await;
    let mut visitor = far.visitor().await;
    assert_eq!(old.hear().await.as_deref(), Some("opened 127.0.0.1"));
    site.shelf
        .publish(&[site.release("2.0.0", Fixture::Scanner)]);
    site.world.sync().await;

    site.world.take_offer(SCANNER).await;

    for refused in [old.ask(&asked).await, old.ask("find mx far.test").await] {
        assert!(refused.contains("this part is ending"), "{refused}");
    }
    visitor.write_all(b"250 kept\n").await.expect("written");
    assert_eq!(old.hear().await.as_deref(), Some("heard 250 kept"));
}

#[tokio::test(flavor = "multi_thread")]
async fn looking_up_names_is_a_right_of_its_own() {
    let far = Far::open().await;
    let site = Site::reaching(connects(far.port(), "\"any\"")).await;
    let mut client = site.connect(FIRST).await;
    assert_eq!(client.ask("find mx nothing.test").await, "found Ok(None)");

    withdraw(&site, "lookups", None).await;

    let answer = client.ask("find mx far.test").await;
    assert_eq!(answer, "found Err(Failure::Denied)");
    client
        .say(&format!("connect delivery {HOST} {}", far.port()))
        .await;
    let _visitor = far.visitor().await;
    assert_eq!(client.hear().await.as_deref(), Some("opened 127.0.0.1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_asks_in_plain_words_and_again_when_it_wants_more() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    let version = |version, hosts| {
        let mut made = release(SCANNER, version, Fixture::Scanner);
        made.scopes = SCOPES;
        made.sections = format!("{PORT}{}", connects(25, hosts)).leak();
        made
    };
    shelf.publish(&[version("1.0.0", "[\"*.example.org\"]")]);
    world.subscribe(&shelf).await;
    let before = world.offer(SCANNER).await;
    let narrow = view(&before, "outbound");
    assert_eq!(narrow["title"], "Connect to *.example.org on port 25");
    let hint = narrow["hint"].as_str().expect("a hint");
    assert!(hint.ends_with("The app says: Delivers letters"), "{hint}");
    let lookups = view(&before, "lookups");
    assert_eq!(lookups["title"], "Look up names on the internet");

    world.take_offer(SCANNER).await;
    shelf.publish(&[version("2.0.0", "\"any\"")]);
    world.sync().await;
    let offer = world.offer(SCANNER).await;

    assert_eq!(offer["isAskingForMore"], true, "{offer}");
    let wide = view(&offer, "outbound-any");
    assert_eq!(wide["isNew"], true);
    let title = "Connect to any server on the internet on port 25";
    assert_eq!(wide["title"], title);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_permanent_part_connects() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    let mut made = release("chain-tail", "1.0.0", Fixture::Tail);
    made.sections = connects(25, "\"any\"");
    shelf.publish(&[made]);
    world.subscribe(&shelf).await;

    let offer = world.offer("chain-tail").await;

    let text = offer.to_string();
    assert!(text.contains("no permanent part"), "{text}");
}

async fn opened(site: &Site, far: &Far, node: &str) -> (Client, TcpStream) {
    let mut client = site.connect(node).await;
    let port = far.port();
    client.say(&format!("connect delivery {HOST} {port}")).await;
    let visitor = far.visitor().await;
    assert_eq!(client.hear().await.as_deref(), Some("opened 127.0.0.1"));
    (client, visitor)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_that_hears_nothing_ends_what_is_open_in_time() {
    let far = Far::open().await;
    let port = far.port();
    let site = Site::reaching(connects(port, "\"any\"")).await;
    mute(&site.world.app).await;
    let _second = site.second_node().await;
    let (_client, visitor) = opened(&site, &far, SECOND).await;

    withdraw(&site, "outbound-any", Some(&port.to_string())).await;

    assert!(is_hung_up(visitor).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_without_a_database_ends_what_is_open_in_time() {
    let far = Far::open().await;
    let site = Site::reaching(connects(far.port(), "\"any\"")).await;
    let _second = site.second_node().await;
    let (_client, visitor) = opened(&site, &far, SECOND).await;

    stall(&site.world.app, A_LONG_STALL).await;

    assert!(is_hung_up(visitor).await);
}
