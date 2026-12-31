use crate::error::Result;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

const PIECE: usize = 64 * 1024;
const LOOK_AGAIN: Duration = Duration::from_millis(20);

pub struct Relay {
    line: Arc<Line>,
    pub port: u16,
}

struct Line {
    one_way_micros: AtomicU64,
    is_cut: AtomicBool,
    round_trips: AtomicU64,
}

struct Piece {
    due: Instant,
    bytes: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Asking,
    Answering,
}

impl Relay {
    pub fn start(bind: &str, to: String) -> Result<Self> {
        let listener = TcpListener::bind(bind)?;
        let port = listener.local_addr()?.port();
        let line = Arc::new(Line {
            one_way_micros: AtomicU64::new(0),
            is_cut: AtomicBool::new(false),
            round_trips: AtomicU64::new(0),
        });
        let shared = Arc::clone(&line);
        thread::spawn(move || {
            for asked in listener.incoming().flatten() {
                if let Ok(answering) = TcpStream::connect(&to) {
                    join(asked, answering, &shared);
                }
            }
        });
        Ok(Self { line, port })
    }

    pub fn set_round_trip(&self, millis: u64) {
        self.line
            .one_way_micros
            .store(millis * 500, Ordering::Relaxed);
    }

    pub fn cut(&self, is_cut: bool) {
        self.line.is_cut.store(is_cut, Ordering::Relaxed);
    }

    pub fn round_trips(&self) -> u64 {
        self.line.round_trips.load(Ordering::Relaxed)
    }
}

fn join(asked: TcpStream, answering: TcpStream, line: &Arc<Line>) {
    let _ = asked.set_nodelay(true);
    let _ = answering.set_nodelay(true);
    let (Ok(asked_too), Ok(answering_too)) = (asked.try_clone(), answering.try_clone()) else {
        return;
    };
    let was_answered = Arc::new(AtomicBool::new(true));
    carry(asked, answering, line, (&was_answered, Way::Asking));
    carry(
        answering_too,
        asked_too,
        line,
        (&was_answered, Way::Answering),
    );
}

fn carry(
    from: TcpStream,
    to: TcpStream,
    line: &Arc<Line>,
    (was_answered, way): (&Arc<AtomicBool>, Way),
) {
    let (sender, pieces) = channel();
    let (reading, writing) = (Arc::clone(line), Arc::clone(line));
    let was_answered = Arc::clone(was_answered);
    thread::spawn(move || read(from, &sender, &reading, (&was_answered, way)));
    thread::spawn(move || write(to, &pieces, &writing));
}

fn read(
    mut from: TcpStream,
    sender: &Sender<Piece>,
    line: &Line,
    (was_answered, way): (&AtomicBool, Way),
) {
    let mut buffer = vec![0_u8; PIECE];
    while let Ok(count) = from.read(&mut buffer) {
        if count == 0 {
            return;
        }
        let before = was_answered.swap(way == Way::Answering, Ordering::Relaxed);
        if way == Way::Asking && before {
            line.round_trips.fetch_add(1, Ordering::Relaxed);
        }
        let later = Duration::from_micros(line.one_way_micros.load(Ordering::Relaxed));
        let piece = Piece {
            due: Instant::now() + later,
            bytes: buffer[..count].to_vec(),
        };
        if sender.send(piece).is_err() {
            return;
        }
    }
}

fn write(mut to: TcpStream, pieces: &Receiver<Piece>, line: &Line) {
    while let Ok(piece) = pieces.recv() {
        sleep(piece.due.saturating_duration_since(Instant::now()));
        while line.is_cut.load(Ordering::Relaxed) {
            sleep(LOOK_AGAIN);
        }
        if to.write_all(&piece.bytes).is_err() {
            break;
        }
    }
    let _ = to.shutdown(Shutdown::Both);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn echo() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                thread::spawn(move || {
                    let mut buffer = [0_u8; 16];
                    while let Ok(count @ 1..) = stream.read(&mut buffer) {
                        stream.write_all(&buffer[..count]).unwrap();
                    }
                });
            }
        });
        address
    }

    fn ask(stream: &mut TcpStream) -> Duration {
        let begun = Instant::now();
        let mut buffer = [0_u8; 4];
        stream.write_all(b"ping").unwrap();
        stream.read_exact(&mut buffer).unwrap();
        begun.elapsed()
    }

    #[test]
    fn a_question_takes_the_added_round_trip_and_is_counted() {
        let relay = Relay::start("127.0.0.1:0", echo()).unwrap();
        relay.set_round_trip(60);
        let mut stream = TcpStream::connect(("127.0.0.1", relay.port)).unwrap();

        let taken = ask(&mut stream);
        ask(&mut stream);

        assert!(taken >= Duration::from_millis(60), "{taken:?}");
        assert_eq!(relay.round_trips(), 2);
    }

    #[test]
    fn nothing_passes_a_cut_line_until_it_is_mended() {
        let relay = Relay::start("127.0.0.1:0", echo()).unwrap();
        let mut stream = TcpStream::connect(("127.0.0.1", relay.port)).unwrap();
        ask(&mut stream);
        relay.cut(true);
        stream
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        stream.write_all(b"ping").unwrap();
        let mut buffer = [0_u8; 4];
        assert!(stream.read_exact(&mut buffer).is_err());

        relay.cut(false);
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();

        stream.read_exact(&mut buffer).unwrap();
        assert_eq!(&buffer, b"ping");
    }
}
