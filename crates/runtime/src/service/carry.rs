use std::{io, sync::Arc, time::Duration};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    sync::{OwnedSemaphorePermit, Semaphore, mpsc::Receiver},
    time::Instant,
};
use tokio_rustls::{
    LazyConfigAcceptor, TlsConnector,
    rustls::{pki_types::ServerName, server::Acceptor},
};
use tokio_util::sync::CancellationToken;

use super::{
    Certificates, Failure, Trust,
    limits::CHUNK,
    room::{Asked, Order, Room, Seat},
    signing::Signing,
    sniff::{self, Answer, Start},
};

const REST: Duration = Duration::from_millis(50);
const MOST_HELD: usize = 4 * 1024;

#[cfg(target_os = "linux")]
const UNSENT_BYTES: u32 = 64 * 1024;

pub(super) trait Wire: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send> Wire for T {}

pub(super) struct Port {
    pub(super) name: Arc<str>,
    pub(super) is_secure: bool,
    pub(super) certificates: Arc<dyn Certificates>,
}

pub(super) enum Side<'a> {
    Door(&'a Port),
    Outward { server_name: String },
}

pub(super) struct Carrier<'a> {
    room: &'a Room,
    side: Side<'a>,
    line: u64,
    wire: Box<dyn Wire>,
    pending: Option<Vec<u8>>,
    wants_data: bool,
    has_heard: bool,
    first_until: Option<Instant>,
    opening: Option<Vec<u8>>,
    answer: Option<Answer>,
    held: Vec<u8>,
    rests_at: Option<Instant>,
    signing: Signing,
}

pub(super) async fn carry(room: Arc<Room>, port: Arc<Port>, stream: TcpStream, seat: Seat) {
    let Seat {
        line,
        mut orders,
        cut,
    } = seat;
    let peer = stream.peer_addr();
    let mut carrier = Carrier::new(&room, Side::Door(&port), line, stream);
    let work = async {
        if !room.is_welcome(line).await {
            return Err(io::Error::other("not allowed from here"));
        }
        if port.is_secure {
            carrier.accept_encryption().await?;
        } else {
            carrier.watch_for_the_web();
        }
        room.arrived(line, &port.name, peer?.ip(), port.is_secure);
        carrier.follow_all(&mut orders).await
    };
    until_it_ends(&room, line, &cut, work).await;
}

pub(super) async fn until_it_ends(
    room: &Room,
    line: u64,
    cut: &CancellationToken,
    work: impl Future<Output = io::Result<()>>,
) {
    let ended: io::Result<()> = tokio::select! {
        biased;
        () = cut.cancelled() => Err(io::Error::other("closed by the server")),
        () = room.stays_unknown(line) => Err(io::Error::other("did not say who it is in time")),
        ended = work => ended,
    };
    let reason = ended.map_or_else(|error| error.to_string(), |()| "closed".to_owned());
    room.left(line, reason);
}

impl<'a> Carrier<'a> {
    pub(super) fn new(room: &'a Room, side: Side<'a>, line: u64, stream: TcpStream) -> Self {
        let _delay = stream.set_nodelay(true);
        keep_little_in_the_kernel(&stream);
        let answer = matches!(side, Side::Door(_)).then(Answer::default);
        Self {
            room,
            side,
            line,
            wire: Box::new(stream),
            pending: None,
            wants_data: false,
            has_heard: false,
            first_until: None,
            opening: None,
            answer,
            held: Vec::new(),
            rests_at: None,
            signing: Signing::new(),
        }
    }

    pub(super) async fn follow_all(&mut self, orders: &mut Receiver<Order>) -> io::Result<()> {
        loop {
            let order = self.next_order(orders).await?;
            if !self.follow(order).await? {
                return Ok(());
            }
        }
    }

    fn patience(&mut self) -> Instant {
        let now = Instant::now();
        let limits = &self.room.limits;
        if matches!(self.side, Side::Outward { .. }) {
            return now + limits.outward_quiet;
        }
        if self.has_heard {
            return now + limits.quiet;
        }
        *self.first_until.get_or_insert(now + limits.first_data)
    }

    async fn next_order(&mut self, orders: &mut Receiver<Order>) -> io::Result<Order> {
        loop {
            let until = self.patience();
            let rests_at = self.rests_at;
            tokio::select! {
                biased;
                order = orders.recv() => {
                    return order.ok_or_else(|| io::Error::other("closed by the server"));
                }
                () = tokio::time::sleep_until(rests_at.unwrap_or(until)), if rests_at.is_some() => {
                    self.release().await?;
                }
                room = reserve(&self.room.in_bytes, self.pending.as_ref()),
                    if self.pending.is_some() =>
                {
                    if let Some(bytes) = self.pending.take() {
                        self.room.received(self.line, bytes, room?);
                    }
                }
                () = tokio::time::sleep_until(until), if self.is_idle() => {
                    return Err(io::Error::other("quiet for too long"));
                }
                read = tokio::time::timeout_at(until, read(&mut self.wire)), if self.wants_data => {
                    self.hear(read.map_err(|_| io::Error::other("quiet for too long"))??)?;
                }
            }
        }
    }

    fn hear(&mut self, bytes: Vec<u8>) -> io::Result<()> {
        let bytes = self.signing.heard(bytes)?;
        if bytes.is_empty() {
            return Ok(());
        }
        let bytes = match self.opening.take() {
            Some(mut held) => {
                held.extend_from_slice(&bytes);
                match sniff::start(&held) {
                    Start::Browser => return Err(io::Error::other("this is a browser")),
                    Start::Undecided => {
                        self.opening = Some(held);
                        return Ok(());
                    }
                    Start::Other => held,
                }
            }
            None => bytes,
        };
        self.pending = Some(bytes);
        self.has_heard = true;
        self.wants_data = false;
        Ok(())
    }

    fn is_idle(&self) -> bool {
        matches!(self.side, Side::Outward { .. }) && !self.wants_data
    }

    async fn follow(&mut self, order: Order) -> io::Result<bool> {
        match order {
            Order::Receive => self.wants_data = true,
            Order::Send(bytes) => {
                self.signing.said(&bytes);
                self.write(&bytes).await?;
            }
            Order::Secret(asked) => {
                let sent = self.sign_in(&asked).await?;
                asked.answer(sent);
            }
            Order::Secure(last) => {
                self.wants_data = false;
                self.pending = None;
                self.opening = None;
                self.write(&last).await?;
                self.release().await?;
                self.accept_encryption().await?;
                self.room.secured(self.line);
            }
            Order::Encrypt(trust) => {
                self.wants_data = false;
                self.pending = None;
                self.ask_for_encryption(trust).await?;
                self.room.secured(self.line);
            }
            Order::Close => {
                self.release().await?;
                let _closed =
                    tokio::time::timeout(self.room.limits.handshake, self.wire.shutdown()).await;
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn watch_for_the_web(&mut self) {
        self.opening = Some(Vec::new());
        self.answer = Some(Answer::default());
    }

    async fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        if self.is_held_back(bytes)? {
            return Ok(());
        }
        if self.held.is_empty() {
            return self.put(bytes).await;
        }
        self.held.extend_from_slice(bytes);
        self.release().await
    }

    fn is_held_back(&mut self, bytes: &[u8]) -> io::Result<bool> {
        let Some(answer) = &mut self.answer else {
            return Ok(false);
        };
        let start = answer.goes_on(bytes);
        let is_too_much = self.held.len() + bytes.len() > MOST_HELD;
        match start {
            Start::Browser => Err(io::Error::other("this would answer a browser")),
            Start::Undecided if is_too_much => Err(io::Error::other("this would answer a browser")),
            Start::Undecided => {
                self.held.extend_from_slice(bytes);
                self.rests_at = Some(Instant::now() + REST);
                Ok(true)
            }
            Start::Other => {
                self.answer = None;
                Ok(false)
            }
        }
    }

    async fn release(&mut self) -> io::Result<()> {
        self.rests_at = None;
        let held = std::mem::take(&mut self.held);
        if held.is_empty() {
            return Ok(());
        }
        self.put(&held).await
    }

    async fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.hand_over(bytes).await?;
        self.room.sent(self.line, bytes.len());
        Ok(())
    }

    async fn hand_over(&mut self, bytes: &[u8]) -> io::Result<()> {
        let writing = async {
            self.wire.write_all(bytes).await?;
            self.wire.flush().await
        };
        tokio::time::timeout(self.room.limits.write, writing)
            .await
            .map_err(|_| io::Error::other("the other side does not take its data"))?
    }

    async fn sign_in(&mut self, asked: &Asked) -> io::Result<Result<(), Failure>> {
        if let Err(failure) = self.signing.admits(asked) {
            return Ok(Err(failure));
        }
        let key = match self.room.kept_key(self.line, asked.name()).await {
            Ok(key) => key,
            Err(failure) => {
                self.signing.missed();
                return Ok(Err(failure));
            }
        };
        let answer = self.signing.answer(asked.form(), key);
        self.hand_over(&answer).await.map(Ok)
    }

    async fn accept_encryption(&mut self) -> io::Result<()> {
        let Side::Door(port) = &self.side else {
            return Err(io::Error::other("the other side encrypts this connection"));
        };
        let config = port
            .certificates
            .current()
            .ok_or_else(|| io::Error::other("the server has no certificate"))?;
        let plain = self.take_wire();
        let shaking = async {
            let start = LazyConfigAcceptor::new(Acceptor::default(), plain).await?;
            let offered = start.client_hello().alpn();
            if offered.is_some_and(|mut names| names.any(sniff::is_of_the_web)) {
                return Err(io::Error::other("this is a browser"));
            }
            start.into_stream(config).await
        };
        let secured = in_time(self.room.limits.handshake, shaking).await?;
        self.wire = Box::new(secured);
        self.watch_for_the_web();
        Ok(())
    }

    pub(super) async fn ask_for_encryption(&mut self, trust: Trust) -> io::Result<()> {
        let Side::Outward { server_name } = &self.side else {
            return Err(io::Error::other("this side encrypts the connection"));
        };
        let name = ServerName::try_from(server_name.clone()).map_err(io::Error::other)?;
        let config = self.room.encryption(trust).map_err(io::Error::other)?;
        let plain = self.take_wire();
        let secured = in_time(
            self.room.limits.handshake,
            TlsConnector::from(config).connect(name, plain),
        )
        .await?;
        self.wire = Box::new(secured);
        self.signing.encrypted(trust);
        Ok(())
    }

    fn take_wire(&mut self) -> Box<dyn Wire> {
        std::mem::replace(&mut self.wire, Box::new(tokio::io::empty()))
    }
}

async fn in_time<T>(
    longest: Duration,
    shaking: impl Future<Output = io::Result<T>>,
) -> io::Result<T> {
    tokio::time::timeout(longest, shaking)
        .await
        .map_err(|_| io::Error::other("the encryption did not start in time"))?
}

#[cfg(target_os = "linux")]
fn keep_little_in_the_kernel(stream: &TcpStream) {
    let _unchanged = socket2::SockRef::from(stream).set_tcp_notsent_lowat(UNSENT_BYTES);
}

#[cfg(not(target_os = "linux"))]
fn keep_little_in_the_kernel(_stream: &TcpStream) {}

async fn reserve(
    in_bytes: &Arc<Semaphore>,
    bytes: Option<&Vec<u8>>,
) -> io::Result<OwnedSemaphorePermit> {
    let count = bytes.map_or(0, Vec::len);
    in_bytes
        .clone()
        .acquire_many_owned(u32::try_from(count).unwrap_or(u32::MAX))
        .await
        .map_err(io::Error::other)
}

async fn read(wire: &mut Box<dyn Wire>) -> io::Result<Vec<u8>> {
    let mut buffer = vec![0; CHUNK];
    let count = wire.read(&mut buffer).await?;
    if count == 0 {
        return Err(io::Error::other("closed by the other side"));
    }
    buffer.truncate(count);
    buffer.shrink_to_fit();
    Ok(buffer)
}
