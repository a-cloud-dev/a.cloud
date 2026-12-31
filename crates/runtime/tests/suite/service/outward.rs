use std::{net::SocketAddr, sync::atomic::Ordering, time::Duration};

use acloud_runtime::{Pace, ServiceLimits};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpListener, TcpStream},
};
use tokio_rustls::TlsAcceptor;

use super::{
    guest,
    house::{Client, House, PATIENCE},
};

pub const SOON: Duration = Duration::from_secs(20);

pub struct Far {
    listener: TcpListener,
    address: SocketAddr,
}

impl Far {
    async fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        Self { listener, address }
    }

    pub async fn of(house: &House, name: &str) -> Self {
        let far = Self::open().await;
        house.host.leads(name, &[far.address]);
        far
    }

    pub async fn visitor(&self) -> Client<TcpStream> {
        let visitor = tokio::time::timeout(PATIENCE, self.listener.accept()).await;
        Client::new(visitor.unwrap().unwrap().0)
    }

    async fn is_visited(&self) -> bool {
        let short = Duration::from_millis(300);
        tokio::time::timeout(short, self.listener.accept())
            .await
            .is_ok()
    }
}

pub async fn encrypted(
    house: &House,
    visitor: Client<TcpStream>,
) -> std::io::Result<Client<impl AsyncRead + AsyncWrite + Unpin + use<>>> {
    let acceptor = TlsAcceptor::from(house.certificate.server.clone());
    acceptor.accept(visitor.into_inner()).await.map(Client::new)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_connects_talks_and_hangs_up() {
    let house = House::open(ServiceLimits::default()).await;
    let far = Far::of(&house, "localhost").await;
    let mut client = house.enter().await;

    client.say("connect out localhost 25").await;
    let mut visitor = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");
    visitor.say("220 welcome").await;
    assert_eq!(client.hear().await, "heard 220 welcome");
    client.say("pass HELO").await;
    assert_eq!(visitor.hear().await, "HELO");
    client.say("hang").await;

    assert!(visitor.is_closed_within(SOON).await);
    assert_eq!(client.hear().await, "gone closed");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_hears_that_the_other_side_is_gone() {
    let house = House::open(ServiceLimits::default()).await;
    let far = Far::of(&house, "localhost").await;
    let mut client = house.enter().await;
    client.say("connect out localhost 25").await;
    let visitor = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");

    drop(visitor);

    assert!(client.hear().await.starts_with("gone "));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_switches_to_encryption_and_drops_what_came_before() {
    let house = House::open(ServiceLimits::default()).await;
    let far = Far::of(&house, "localhost").await;
    let mut client = house.enter().await;
    client.say("connect out localhost 25").await;
    let visitor = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");

    client.say("encrypt verified").await;
    let mut visitor = encrypted(&house, visitor).await.unwrap();

    assert_eq!(client.hear().await, "secured");
    visitor.say("hidden").await;
    assert_eq!(client.hear().await, "heard hidden");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_certificate_for_another_name_is_taken_only_when_any_will_do() {
    let house = House::open(ServiceLimits::default()).await;
    let far = Far::of(&house, "other.test").await;
    let mut client = house.enter().await;

    client.say("connect out other.test 465 verified").await;
    let refused = encrypted(&house, far.visitor().await).await;
    assert!(refused.is_err());
    let answer = client.hear().await;
    assert!(
        answer.starts_with("not opened Failure::Unavailable"),
        "{answer}"
    );

    client.say("connect out other.test 465 any").await;
    let mut visitor = encrypted(&house, far.visitor().await).await.unwrap();
    assert_eq!(client.hear().await, "opened 127.0.0.1");
    visitor.say("hidden").await;
    assert_eq!(client.hear().await, "heard hidden");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_switch_that_fails_ends_the_connection() {
    let house = House::open(ServiceLimits::default()).await;
    let far = Far::of(&house, "other.test").await;
    let mut client = house.enter().await;
    client.say("connect out other.test 25").await;
    let visitor = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");

    client.say("encrypt verified").await;

    assert!(encrypted(&house, visitor).await.is_err());
    assert!(client.hear().await.starts_with("gone "));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_not_allowed_is_never_reached() {
    let house = House::open(ServiceLimits::default()).await;
    let far = Far::open().await;
    let mut client = house.enter().await;

    let port = far.address.port();
    let answer = client.ask(&format!("connect out localhost {port}")).await;

    assert_eq!(answer, "not opened Failure::Denied");
    assert!(!far.is_visited().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_next_address_is_tried_when_the_first_refuses() {
    let house = House::open(ServiceLimits::default()).await;
    let gone = Far::open().await.address;
    let far = Far::open().await;
    house.host.leads("two.test", &[gone, far.address]);
    house.host.leads("gone.test", &[gone]);
    let mut client = house.enter().await;

    client.say("connect out two.test 25").await;
    let _visitor = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");

    let answer = client.ask("connect out gone.test 25").await;
    assert!(
        answer.starts_with("not opened Failure::Unavailable"),
        "{answer}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_withdrawn_right_closes_what_is_open() {
    let house = House::open(ServiceLimits::default()).await;
    let far = Far::of(&house, "localhost").await;
    let mut client = house.enter().await;
    client.say("connect out localhost 25").await;
    let mut visitor = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");

    house.host.routes.lock().unwrap().clear();
    house.review().await;

    assert!(visitor.is_closed_within(SOON).await);
    assert_eq!(client.hear().await, "gone closed by the server");
    assert_eq!(client.ask("echo still here").await, "still here");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_reaches_only_so_many_servers_at_once() {
    let house = House::open(ServiceLimits {
        max_outward: 3,
        max_outward_per_address: 2,
        ..ServiceLimits::default()
    })
    .await;
    let far = Far::of(&house, "localhost").await;
    let mut client = house.enter().await;
    let mut visitors = Vec::new();
    for _ in 0..2 {
        client.say("connect out localhost 25").await;
        visitors.push(far.visitor().await);
        assert_eq!(client.hear().await, "opened 127.0.0.1");
    }

    let third = client.ask("connect out localhost 25").await;
    assert_eq!(third, "not opened Failure::Limit");

    visitors.clear();
    assert!(client.hear().await.starts_with("gone "));
    assert!(client.hear().await.starts_with("gone "));
    client.say("connect out localhost 25").await;
    let _visitor = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_opens_no_more_than_its_whole_share() {
    let house = House::open(ServiceLimits {
        max_outward: 1,
        ..ServiceLimits::default()
    })
    .await;
    let far = Far::of(&house, "localhost").await;
    let mut client = house.enter().await;
    client.say("connect out localhost 25").await;
    let _visitor = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");

    let second = client.ask("connect out localhost 25").await;

    assert_eq!(second, "not opened Failure::Limit");
    assert!(!far.is_visited().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_stays_silent_is_given_up() {
    let house = House::open(ServiceLimits {
        connect: Duration::from_millis(400),
        outward_quiet: Duration::from_millis(400),
        ..ServiceLimits::default()
    })
    .await;
    let far = Far::of(&house, "localhost").await;
    let mut client = house.enter().await;

    let unencrypted = client.ask("connect out localhost 465 any").await;
    assert!(
        unencrypted.contains("did not answer in time"),
        "{unencrypted}"
    );

    let _first = far.visitor().await;
    client.say("connect out localhost 25").await;
    let _second = far.visitor().await;
    assert_eq!(client.hear().await, "opened 127.0.0.1");
    assert_eq!(client.hear().await, "gone quiet for too long");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lookup_tells_nothing_there_from_not_known() {
    let house = House::open(ServiceLimits {
        lookup: Duration::from_millis(300),
        ..ServiceLimits::default()
    })
    .await;
    let mut client = house.enter().await;

    let found = client.ask("find addresses example.test").await;
    assert!(
        found.contains("192.0.2.7") && found.contains("ttl: 60"),
        "{found}"
    );
    assert_eq!(client.ask("find mx nothing.test").await, "found Ok(None)");
    for failing in ["broken.test", "slow.test", "lost.test"] {
        let failed = client.ask(&format!("find mx {failing}")).await;
        assert!(
            failed.starts_with("found Err(Failure::Unavailable"),
            "{failed}"
        );
    }
    let empty = client.ask("find mx ").await;
    assert_eq!(empty, "found Err(Failure::Invalid)");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_route_the_server_loses_is_answered_too() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;

    let answer = client.ask("connect out lost.test 25").await;

    assert!(
        answer.starts_with("not opened Failure::Unavailable"),
        "{answer}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn names_that_are_too_long_are_refused_before_anyone_is_asked() {
    let house = House::open(ServiceLimits::default()).await;
    let mut client = house.enter().await;
    let long = "a".repeat(254);

    for asked in [
        format!("connect out {long} 25"),
        format!("connect {} localhost 25", "n".repeat(41)),
    ] {
        assert_eq!(client.ask(&asked).await, "not opened Failure::Invalid");
    }
    let lookup = client.ask(&format!("find mx {long}")).await;

    assert_eq!(lookup, "found Err(Failure::Invalid)");
    assert!(house.host.asked.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_that_asks_too_fast_is_refused_before_its_rights_are_read() {
    let slow = Pace {
        at_once: 2,
        gap: Duration::from_secs(3_600),
    };
    let house = House::open(ServiceLimits {
        connects: slow,
        lookups: slow,
        ..ServiceLimits::default()
    })
    .await;
    let mut client = house.enter().await;
    for _ in 0..2 {
        let refused = client.ask("connect out nowhere.test 25").await;
        assert_eq!(refused, "not opened Failure::Denied");
        assert_eq!(client.ask("find mx nothing.test").await, "found Ok(None)");
    }

    let third = client.ask("connect out nowhere.test 25").await;
    let lookup = client.ask("find mx nothing.test").await;

    assert_eq!(third, "not opened Failure::Limit");
    assert_eq!(lookup, "found Err(Failure::Limit)");
    let asked = house.host.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 4, "{asked:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn both_parts_of_an_update_have_one_share() {
    let house = House::open(ServiceLimits {
        max_outward: 1,
        ..ServiceLimits::default()
    })
    .await;
    let far = Far::of(&house, "localhost").await;
    let _first = house.enter().await;
    let mut old = house.enter().await;
    old.say("connect out localhost 25").await;
    let _visitor = far.visitor().await;
    assert_eq!(old.hear().await, "opened 127.0.0.1");

    let update = house.replace(guest::part(), Duration::from_secs(4));
    let visit = async {
        while old.ask("step upper milk").await == "step MILK" {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let mut new = house.enter().await;
        assert_eq!(new.ask("step upper milk").await, "step MILK");
        let second = new.ask("connect out localhost 25").await;
        assert_eq!(second, "not opened Failure::Limit");
    };

    let (updated, ()) = tokio::join!(update, visit);
    updated.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_route_nobody_waits_for_is_given_up() {
    let house = House::open(ServiceLimits {
        connect: Duration::from_millis(200),
        ..ServiceLimits::default()
    })
    .await;
    let mut client = house.enter().await;

    let answer = client.ask("connect out slow.test 25").await;

    assert!(answer.contains("did not answer in time"), "{answer}");
    let until = tokio::time::Instant::now() + SOON;
    while house.host.on_the_way.load(Ordering::SeqCst) > 0 {
        assert!(tokio::time::Instant::now() < until, "the route goes on");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
