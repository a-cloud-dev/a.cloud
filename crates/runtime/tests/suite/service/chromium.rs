use std::{
    net::SocketAddr,
    path::Path,
    sync::{Arc, Mutex},
};

use acloud_runtime::ServiceLimits;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    process::Command,
};

use super::{
    browsers::has_heard_a_browser,
    house::{House, PATIENCE},
};

type Firsts = Arc<Mutex<Vec<Vec<u8>>>>;

async fn pass_on(mut browser: TcpStream, port: SocketAddr, firsts: Firsts) {
    let mut first = vec![0; 4_096];
    let Ok(count @ 1..) = browser.read(&mut first).await else {
        return;
    };
    first.truncate(count);
    firsts.lock().unwrap().push(first.clone());
    let Ok(mut part) = TcpStream::connect(port).await else {
        return;
    };
    if part.write_all(&first).await.is_ok() {
        let _ended = tokio::io::copy_bidirectional(&mut browser, &mut part).await;
    }
}

async fn watched(port: SocketAddr) -> (u16, Firsts) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let firsts = Firsts::default();
    let kept = firsts.clone();
    tokio::spawn(async move {
        while let Ok((browser, _)) = listener.accept().await {
            tokio::spawn(pass_on(browser, port, kept.clone()));
        }
    });
    (address.port(), firsts)
}

async fn visit(address: &str) -> String {
    let browser = std::env::var("ACLOUD_CHROMIUM").expect("name a Chromium in ACLOUD_CHROMIUM");
    let own: String = address
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let profile = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("chromium-{own}"));
    let page = Command::new(browser)
        .args(["--headless", "--ignore-certificate-errors", "--dump-dom"])
        .args(["--timeout=5000", "--no-first-run"])
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg(address)
        .kill_on_drop(true)
        .output();
    let page = tokio::time::timeout(PATIENCE, page)
        .await
        .expect("the browser does not end")
        .unwrap();
    String::from_utf8_lossy(&page.stdout).into_owned()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a Chromium, named in ACLOUD_CHROMIUM"]
async fn chromium_gets_nothing_through_to_the_part() {
    let house = House::open(ServiceLimits::default()).await;
    house.enter().await;
    let ways = [("http", 0), ("https", 0), ("https", 1)];
    for (scheme, port) in ways {
        let (relay, firsts) = watched(house.service.addresses()[port]).await;
        let address = format!("{scheme}://localhost:{relay}/");
        visit(&address).await;
        assert!(
            !firsts.lock().unwrap().is_empty(),
            "{address} was not visited"
        );
        assert!(!has_heard_a_browser(&house), "{address}");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a Chromium, named in ACLOUD_CHROMIUM"]
async fn chromium_shows_no_page_that_a_part_sends_on_its_own() {
    let house = House::open(ServiceLimits::default()).await;
    house.enter().await;
    for port in [4, 5] {
        let (relay, firsts) = watched(house.service.addresses()[port]).await;
        let address = format!("http://localhost:{relay}/");
        let shown = visit(&address).await;
        assert!(
            !firsts.lock().unwrap().is_empty(),
            "{address} was not visited"
        );
        assert!(!shown.contains("owned"), "{address}: {shown}");
    }
}
