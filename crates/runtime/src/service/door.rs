use std::{net::IpAddr, sync::Arc, time::Duration};

use tokio::{
    net::{TcpListener, TcpStream},
    sync::watch,
};
use tokio_util::sync::CancellationToken;

use super::{
    carry::{self, Port},
    part::Rooms,
    room::Room,
};

const AFTER_FAILURE: Duration = Duration::from_millis(50);

pub(super) struct Door {
    pub(super) listener: TcpListener,
    pub(super) port: Arc<Port>,
    pub(super) rooms: watch::Receiver<Rooms>,
    pub(super) stop: CancellationToken,
}

impl Door {
    pub(super) async fn serve(mut self) {
        let stop = self.stop.clone();
        tokio::select! {
            () = stop.cancelled() => {}
            () = self.accept_all() => {}
        }
    }

    async fn accept_all(&mut self) {
        while let Some(room) = self.open_room().await {
            match self.listener.accept().await {
                Ok((stream, peer)) => self.admit(&room, stream, peer.ip()),
                Err(_) => tokio::time::sleep(AFTER_FAILURE).await,
            }
        }
    }

    async fn open_room(&mut self) -> Option<Arc<Room>> {
        loop {
            let mut current = self.rooms.borrow_and_update().clone();
            tokio::select! {
                found = current.wait_for(Option::is_some) => {
                    if let Ok(room) = found {
                        return room.clone();
                    }
                }
                changed = self.rooms.changed() => {
                    changed.ok()?;
                    continue;
                }
            }
            self.rooms.changed().await.ok()?;
        }
    }

    fn admit(&self, waited_for: &Arc<Room>, stream: TcpStream, peer: IpAddr) {
        let current = self.rooms.borrow().borrow().clone();
        let room = current.unwrap_or_else(|| waited_for.clone());
        if let Some(seat) = room.seat(peer) {
            tokio::spawn(carry::carry(room, self.port.clone(), stream, seat));
        }
    }
}
