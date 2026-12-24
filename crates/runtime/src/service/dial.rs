use std::{net::IpAddr, sync::Arc};

use tokio::net::TcpStream;

use super::{
    Failure, Route, Target, Trust,
    carry::{Carrier, Side, until_it_ends},
    room::{Room, Seat},
};

const SILENT: &str = "it did not answer in time";
const REFUSED: &str = "none of its addresses can be reached";

pub(super) async fn dial(
    room: Arc<Room>,
    target: Arc<Target>,
    encrypted: Option<Trust>,
    seat: Seat,
) {
    let Seat {
        line,
        mut orders,
        cut,
    } = seat;
    let opening =
        tokio::time::timeout(room.limits.connect, opened(&room, line, &target, encrypted));
    let found = tokio::select! {
        biased;
        () = cut.cancelled() => Err(Failure::Unavailable("closed by the server".to_owned())),
        found = opening => found.unwrap_or_else(|_| {
            Err(Failure::Unavailable(SILENT.to_owned()))
        }),
    };
    match found {
        Ok((mut carrier, peer)) => {
            room.opened(line, peer, encrypted.is_some());
            until_it_ends(&room, line, &cut, carrier.follow_all(&mut orders)).await;
        }
        Err(failure) => room.not_opened(line, failure),
    }
}

async fn opened<'a>(
    room: &'a Room,
    line: u64,
    target: &Arc<Target>,
    encrypted: Option<Trust>,
) -> Result<(Carrier<'a>, IpAddr), Failure> {
    let route = room.route(target.clone()).await?;
    let (stream, peer) = entered(room, line, &route).await?;
    let side = Side::Outward {
        server_name: route.server_name,
    };
    let mut carrier = Carrier::new(room, side, line, stream);
    if let Some(trust) = encrypted {
        let shaken = carrier.ask_for_encryption(trust).await;
        shaken.map_err(|error| Failure::Unavailable(error.to_string()))?;
    }
    if room.is_welcome(line).await {
        Ok((carrier, peer))
    } else {
        Err(Failure::Denied)
    }
}

async fn entered(room: &Room, line: u64, route: &Route) -> Result<(TcpStream, IpAddr), Failure> {
    let mut last = Failure::Unavailable(REFUSED.to_owned());
    let tries = u32::try_from(route.addresses.len().max(1)).unwrap_or(u32::MAX);
    let patience = room.limits.connect / tries;
    for address in &route.addresses {
        if !room.goes_to(line, address.ip()) {
            last = Failure::Limit;
            continue;
        }
        match tokio::time::timeout(patience, TcpStream::connect(address)).await {
            Ok(Ok(stream)) => return Ok((stream, address.ip())),
            Ok(Err(error)) => last = Failure::Unavailable(error.to_string()),
            Err(_) => last = Failure::Unavailable(SILENT.to_owned()),
        }
    }
    Err(last)
}
