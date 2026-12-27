#![expect(clippy::expect_used)]

use std::time::{Duration, Instant};

use app::http::server::{ServeOptions, serve};
use axum::Router;
use axum::body::{Body, Bytes};
use axum::routing::{get, post};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const IDLE: Duration = Duration::from_millis(400);
const SLOW: Duration = Duration::from_millis(1500);
const PATIENCE: Duration = Duration::from_secs(5);

async fn later() -> &'static str {
    tokio::time::sleep(SLOW).await;
    "done"
}

async fn trickle() -> Body {
    let chunks = futures_util::stream::unfold(0, |sent| async move {
        if sent == 3 {
            return None;
        }
        tokio::time::sleep(IDLE * 2).await;
        Some((
            Ok::<_, std::io::Error>(Bytes::from_static(b"tick")),
            sent + 1,
        ))
    });
    Body::from_stream(chunks)
}

const BIG: usize = 64 * 1024 * 1024;

async fn big() -> Body {
    Body::from(vec![b'x'; BIG])
}

async fn started() -> std::net::SocketAddr {
    let router = Router::new()
        .route("/slow", get(later))
        .route("/slow", post(|_: Bytes| later()))
        .route("/trickle", get(trickle))
        .route("/big", get(big));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    let options = ServeOptions {
        max_connections: 8,
        header_timeout: PATIENCE,
        idle_timeout: IDLE,
        shutdown_grace: Duration::from_secs(1),
    };
    tokio::spawn(serve(listener, router, options, std::future::pending()));
    address
}

async fn sent(request: &str) -> TcpStream {
    let mut stream = TcpStream::connect(started().await).await.expect("connect");
    stream.write_all(request.as_bytes()).await.expect("send");
    stream
}

async fn read_to_close(stream: &mut TcpStream) -> (String, Duration) {
    let started = Instant::now();
    let mut received = Vec::new();
    let _ = tokio::time::timeout(PATIENCE, stream.read_to_end(&mut received))
        .await
        .expect("the server never closed the connection");
    (
        String::from_utf8_lossy(&received).into_owned(),
        started.elapsed(),
    )
}

#[tokio::test]
async fn a_request_that_is_still_being_answered_is_not_cut() {
    let mut stream = sent("GET /slow HTTP/1.1\r\nHost: a\r\n\r\n").await;

    let (received, _) = read_to_close(&mut stream).await;

    assert!(received.starts_with("HTTP/1.1 200"), "{received:?}");
    assert!(received.ends_with("done"), "{received:?}");
}

#[tokio::test]
async fn work_on_a_request_with_a_body_is_not_cut() {
    let mut stream = sent("POST /slow HTTP/1.1\r\nHost: a\r\nContent-Length: 4\r\n\r\nbody").await;

    let (received, _) = read_to_close(&mut stream).await;

    assert!(received.ends_with("done"), "{received:?}");
}

#[tokio::test]
async fn an_answer_that_streams_slowly_arrives_whole() {
    let mut stream = sent("GET /trickle HTTP/1.1\r\nHost: a\r\n\r\n").await;

    let (received, _) = read_to_close(&mut stream).await;

    assert_eq!(received.matches("tick").count(), 3, "{received:?}");
}

#[tokio::test]
async fn a_silent_client_is_cut() {
    let mut stream = sent("").await;

    let (received, waited) = read_to_close(&mut stream).await;

    assert_eq!(received, "");
    assert!(waited < SLOW * 2, "{waited:?}");
}

#[tokio::test]
async fn a_client_that_stops_in_the_middle_of_its_body_is_cut() {
    let mut stream =
        sent("POST /slow HTTP/1.1\r\nHost: a\r\nContent-Length: 4096\r\n\r\npart").await;

    let (received, waited) = read_to_close(&mut stream).await;

    assert!(!received.contains("done"), "{received:?}");
    assert!(waited < SLOW, "{waited:?}");
}

async fn body_in_steps(step: usize, pause: Duration, steps: usize) -> (String, Duration) {
    let length = step * steps;
    let head = format!(
        "POST /slow HTTP/1.1\r\nHost: a\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n"
    );
    let (mut reader, mut writer) = sent(&head).await.into_split();
    let sending = tokio::spawn(async move {
        for _ in 0..steps {
            if writer.write_all(&vec![b'x'; step]).await.is_err() {
                break;
            }
            tokio::time::sleep(pause).await;
        }
        writer
    });
    let started = Instant::now();
    let mut received = Vec::new();
    let _ = tokio::time::timeout(PATIENCE * 3, reader.read_to_end(&mut received))
        .await
        .expect("the server never closed the connection");
    sending.abort();
    let received = String::from_utf8_lossy(&received).into_owned();
    (received, started.elapsed())
}

#[tokio::test]
async fn a_body_that_only_trickles_is_ended() {
    let (received, waited) = body_in_steps(1, IDLE / 4, 60).await;

    assert!(!received.contains("done"), "{received:?}");
    assert!(waited < IDLE * 8, "{waited:?}");
}

#[tokio::test]
async fn a_body_on_a_slow_line_arrives_whole() {
    let (received, waited) = body_in_steps(1_000, IDLE / 4, 40).await;

    assert!(received.ends_with("done"), "{received:?}");
    assert!(waited > IDLE * 8, "{waited:?}");
}

const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
const NO_WINDOW: &[u8] = &[0, 0, 6, 4, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0];
const DEFAULT_SETTINGS: &[u8] = &[0, 0, 0, 4, 0, 0, 0, 0, 0];
const GET_SLOW: &[u8] = &[
    0, 0, 12, 1, 5, 0, 0, 0, 1, 0x82, 0x86, 0x04, 5, b'/', b's', b'l', b'o', b'w', 0x01, 1, b'a',
];

async fn over_http2(settings: &[u8]) -> TcpStream {
    let mut stream = TcpStream::connect(started().await).await.expect("connect");
    for part in [PREFACE, settings, GET_SLOW] {
        stream.write_all(part).await.expect("send");
    }
    stream
}

#[tokio::test]
async fn an_http2_request_that_is_still_being_answered_is_not_cut() {
    let mut stream = over_http2(DEFAULT_SETTINGS).await;

    let (received, _) = read_to_close(&mut stream).await;

    assert!(received.contains("done"), "{received:?}");
}

const POST_SLOW: &[u8] = &[
    0, 0, 12, 1, 4, 0, 0, 0, 1, 0x83, 0x86, 0x04, 5, b'/', b's', b'l', b'o', b'w', 0x01, 1, b'a',
];
const PART_OF_A_BODY: &[u8] = &[0, 0, 4, 0, 0, 0, 0, 0, 1, b'p', b'a', b'r', b't'];
const PING: &[u8] = &[0, 0, 8, 6, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
const RESET_OR_HEADERS: [u8; 2] = [1, 3];

#[tokio::test]
async fn an_http2_body_that_stops_is_ended_while_the_connection_lives() {
    let mut stream = TcpStream::connect(started().await).await.expect("connect");
    for part in [PREFACE, DEFAULT_SETTINGS, POST_SLOW, PART_OF_A_BODY] {
        stream.write_all(part).await.expect("send");
    }
    let (mut reader, mut writer) = stream.into_split();
    let pings = tokio::spawn(async move {
        while writer.write_all(PING).await.is_ok() {
            tokio::time::sleep(IDLE / 4).await;
        }
    });

    let ended = tokio::time::timeout(SLOW, async {
        let mut head = [0_u8; 9];
        loop {
            reader.read_exact(&mut head).await.expect("a frame");
            let length = u32::from_be_bytes([0, head[0], head[1], head[2]]);
            let mut content = vec![0_u8; length as usize];
            reader.read_exact(&mut content).await.expect("a frame");
            if head[8] == 1 && RESET_OR_HEADERS.contains(&head[3]) {
                return;
            }
        }
    })
    .await;

    pings.abort();
    assert!(ended.is_ok(), "the request waits for its body for ever");
}

#[tokio::test]
async fn an_http2_client_that_accepts_no_answer_is_cut() {
    let mut stream = over_http2(NO_WINDOW).await;

    let (received, waited) = read_to_close(&mut stream).await;

    assert!(!received.contains("done"), "{received:?}");
    assert!(waited < SLOW * 2, "{waited:?}");
}

#[tokio::test]
async fn a_client_that_takes_its_time_to_read_gets_everything() {
    let mut stream = sent("GET /big HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n").await;
    let mut chunk = vec![0_u8; 1024 * 1024];
    let mut received = 0;
    let started = Instant::now();
    while started.elapsed() < IDLE * 4 {
        received += stream.read(&mut chunk).await.expect("read");
        tokio::time::sleep(IDLE / 8).await;
    }
    loop {
        match stream.read(&mut chunk).await.expect("read") {
            0 => break,
            read => received += read,
        }
    }

    assert!(received > BIG, "{received} of {BIG}");
}

const GET_BIG: &[u8] = &[
    0, 0, 11, 1, 5, 0, 0, 0, 1, 0x82, 0x86, 0x04, 4, b'/', b'b', b'i', b'g', 0x01, 1, b'a',
];
const ONE_BYTE_MORE: &[u8] = &[
    0, 0, 4, 8, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 4, 8, 0, 0, 0, 0, 1, 0, 0, 0, 1,
];

async fn is_cut_although_it_sends(settings: &[u8], request: &[u8], alive: &[u8]) -> bool {
    let mut stream = TcpStream::connect(started().await).await.expect("connect");
    for part in [PREFACE, settings, request] {
        stream.write_all(part).await.expect("send");
    }
    let (mut reading, mut writing) = stream.into_split();
    let drained = tokio::spawn(async move {
        let mut received = Vec::new();
        let _ = reading.read_to_end(&mut received).await;
    });
    let started = Instant::now();
    while started.elapsed() < PATIENCE && !drained.is_finished() {
        let _ = writing.write_all(alive).await;
        tokio::time::sleep(IDLE / 4).await;
    }
    drained.is_finished()
}

#[tokio::test]
async fn signs_of_life_do_not_keep_an_answer_that_nobody_takes() {
    let cases = [
        (NO_WINDOW, PING),
        (DEFAULT_SETTINGS, PING),
        (DEFAULT_SETTINGS, ONE_BYTE_MORE),
    ];
    let cut = cases.map(|(settings, alive)| is_cut_although_it_sends(settings, GET_BIG, alive));

    assert_eq!(futures_util::future::join_all(cut).await, [true; 3]);
}

#[tokio::test]
async fn signs_of_life_keep_a_connection_without_a_waiting_answer() {
    assert!(!is_cut_although_it_sends(DEFAULT_SETTINGS, GET_SLOW, PING).await);
}
