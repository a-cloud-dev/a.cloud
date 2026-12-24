use std::{io, sync::Arc};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    sync::{OwnedSemaphorePermit, Semaphore},
    time::Instant,
};
use tokio_rustls::TlsAcceptor;

use super::{
    Certificates,
    limits::CHUNK,
    room::{Order, Room, Seat},
};

trait Wire: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send> Wire for T {}

pub(super) struct Port {
    pub(super) name: Arc<str>,
    pub(super) is_secure: bool,
    pub(super) certificates: Arc<dyn Certificates>,
}

struct Carrier<'a> {
    room: &'a Room,
    port: &'a Port,
    line: u64,
    wire: Box<dyn Wire>,
    pending: Option<Vec<u8>>,
    wants_data: bool,
    has_heard: bool,
    first_until: Option<Instant>,
}

pub(super) async fn carry(room: Arc<Room>, port: Arc<Port>, stream: TcpStream, seat: Seat) {
    let Seat {
        line,
        mut orders,
        cut,
        _place,
    } = seat;
    let peer = stream.peer_addr();
    let _delay = stream.set_nodelay(true);
    let mut carrier = Carrier {
        room: &room,
        port: &port,
        line,
        wire: Box::new(stream),
        pending: None,
        wants_data: false,
        has_heard: false,
        first_until: None,
    };
    let work = async {
        if !room.is_welcome(line).await {
            return Err(io::Error::other("not allowed from here"));
        }
        if port.is_secure {
            carrier.encrypt().await?;
        }
        room.arrived(line, &port.name, peer?.ip(), port.is_secure);
        loop {
            let order = carrier.next_order(&mut orders).await?;
            if !carrier.follow(order).await? {
                return Ok(());
            }
        }
    };
    let ended: io::Result<()> = tokio::select! {
        biased;
        () = cut.cancelled() => Err(io::Error::other("closed by the server")),
        () = room.stays_unknown(line) => Err(io::Error::other("did not say who it is in time")),
        ended = work => ended,
    };
    let reason = ended.map_or_else(|error| error.to_string(), |()| "closed".to_owned());
    room.left(line, reason);
}

impl Carrier<'_> {
    async fn next_order(
        &mut self,
        orders: &mut tokio::sync::mpsc::Receiver<Order>,
    ) -> io::Result<Order> {
        loop {
            let now = Instant::now();
            let until = if self.has_heard {
                now + self.room.limits.quiet
            } else {
                *self
                    .first_until
                    .get_or_insert(now + self.room.limits.first_data)
            };
            tokio::select! {
                biased;
                order = orders.recv() => {
                    return order.ok_or_else(|| io::Error::other("closed by the server"));
                }
                room = reserve(&self.room.in_bytes, self.pending.as_ref()),
                    if self.pending.is_some() =>
                {
                    if let Some(bytes) = self.pending.take() {
                        self.room.received(self.line, bytes, room?);
                    }
                }
                read = tokio::time::timeout_at(until, read(&mut self.wire)), if self.wants_data => {
                    self.pending =
                        Some(read.map_err(|_| io::Error::other("quiet for too long"))??);
                    self.has_heard = true;
                    self.wants_data = false;
                }
            }
        }
    }

    async fn follow(&mut self, order: Order) -> io::Result<bool> {
        match order {
            Order::Receive => self.wants_data = true,
            Order::Send(bytes) => self.write(&bytes).await?,
            Order::Secure(last) => {
                self.wants_data = false;
                self.pending = None;
                self.write(&last).await?;
                self.encrypt().await?;
                self.room.secured(self.line);
            }
            Order::Close => {
                let _closed =
                    tokio::time::timeout(self.room.limits.handshake, self.wire.shutdown()).await;
                return Ok(false);
            }
        }
        Ok(true)
    }

    async fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        let writing = async {
            self.wire.write_all(bytes).await?;
            self.wire.flush().await
        };
        tokio::time::timeout(self.room.limits.write, writing)
            .await
            .map_err(|_| io::Error::other("the other side does not take its data"))??;
        self.room.sent(self.line, bytes.len());
        Ok(())
    }

    async fn encrypt(&mut self) -> io::Result<()> {
        let config = self
            .port
            .certificates
            .current()
            .ok_or_else(|| io::Error::other("the server has no certificate"))?;
        let plain = std::mem::replace(&mut self.wire, Box::new(tokio::io::empty()));
        let shaking = TlsAcceptor::from(config).accept(plain);
        let secured = tokio::time::timeout(self.room.limits.handshake, shaking)
            .await
            .map_err(|_| io::Error::other("the encryption did not start in time"))??;
        self.wire = Box::new(secured);
        Ok(())
    }
}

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
