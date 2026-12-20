use figcraft_collab::message::{decode, decode_server, encode};
use figcraft_collab::{
    Access as AuthorityRole, Client, ClientMsg, Document, Limits, NoRecompute, Outgoing, Server,
};
use figcraft_doc::NodeKind;

mod gate {
    include!(env!("ACLOUD_FIGCRAFT_GATE"));
}

use gate::{Access, Frame, Refusal, Role, Room};

const ROOM: Room = Room {
    workspace: 42,
    node: 44,
    generation: 1,
};

fn access(user: i64, role: Role) -> Access {
    Access {
        room: ROOM,
        user,
        role,
    }
}

fn join(server: &mut Server, a: Access) -> Result<Client, Box<dyn std::error::Error>> {
    let incoming = Client::hello("ignored", "ignored", "ignored", "#AA8800");
    let ClientMsg::Hello(mut hello) = decode::<ClientMsg>(&encode(&incoming)?, 4096)? else {
        return Err("not a hello".into());
    };
    hello.file = a.room.node.to_string();
    hello.token.clear();
    hello.name = a.user.to_string();
    hello.resume = None;
    let role = match a.role {
        Role::View => AuthorityRole::View,
        Role::Edit => AuthorityRole::Edit,
    };
    let (_, out) = server.join_as(hello, role).map_err(|e| format!("{e:?}"))?;
    let Some(Outgoing::To(_, welcome)) = out.into_iter().next() else {
        return Err("no welcome".into());
    };
    Ok(Client::join(decode_server(
        &encode(&welcome)?,
        2 * 1024 * 1024,
    )?)?)
}

fn deliver(target: &mut Client, frames: &[Outgoing]) -> Result<(), Box<dyn std::error::Error>> {
    for frame in frames {
        let msg = match frame {
            Outgoing::To(id, msg) if *id == target.id() => msg,
            Outgoing::All(msg) => msg,
            Outgoing::Others(id, msg) if *id != target.id() => msg,
            _ => continue,
        };
        target.receive(decode_server(&encode(msg)?, 2 * 1024 * 1024)?, &NoRecompute)?;
    }
    Ok(())
}

fn frame(
    msg: ClientMsg,
    enrolled: Access,
    fresh: Option<Access>,
) -> Result<Result<ClientMsg, Refusal>, Box<dyn std::error::Error>> {
    let bytes = encode(&msg)?;
    let wire = decode::<ClientMsg>(&bytes, 2 * 1024 * 1024)?;
    let kind = match wire {
        ClientMsg::Changes { .. } => Frame::Mutation,
        ClientMsg::Presence(_) => Frame::Presence,
        ClientMsg::Ack { .. } => Frame::Ack,
        ClientMsg::Ping => Frame::Ping,
        ClientMsg::Images { .. } => Frame::Images,
        _ => Frame::Unsupported,
    };
    Ok(gate::receive(enrolled, fresh, kind, bytes.len()).map(|()| wire))
}

fn draw(client: &mut Client, name: &str) -> Result<ClientMsg, Box<dyn std::error::Error>> {
    let mut doc = client.document().clone();
    let page = doc.first_page().ok_or("no page")?;
    doc.create(page, NodeKind::Rectangle, name, 5.0, 5.0, 10.0, 10.0)?;
    Ok(client.edit(&doc)?.ok_or("no edit")?)
}

#[test]
fn actual_v2_frames_converge_and_drive_gate_rejects_stale_roles()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = Server::new(Document::new("Northstar"), "", Limits::default());
    let a = access(1, Role::Edit);
    let b = access(2, Role::Edit);
    let c = access(3, Role::View);
    let mut alice = join(&mut server, a)?;
    let mut bob = join(&mut server, b)?;
    let mut viewer = join(&mut server, c)?;
    assert_eq!(viewer.access(), AuthorityRole::View);

    let one = frame(draw(&mut alice, "Left panel")?, a, Some(a))?.map_err(|e| format!("{e:?}"))?;
    let two = frame(draw(&mut bob, "Right panel")?, b, Some(b))?.map_err(|e| format!("{e:?}"))?;
    for (sender, msg) in [(alice.id(), one), (bob.id(), two)] {
        let out = server.receive(sender, msg);
        deliver(&mut alice, &out)?;
        deliver(&mut bob, &out)?;
        deliver(&mut viewer, &out)?;
    }
    assert_eq!(server.seq(), 2);
    assert_eq!(alice.view(), server.replica());
    assert_eq!(bob.view(), server.replica());
    assert_eq!(viewer.view(), server.replica());

    let denied = draw(&mut viewer, "Never accepted")?;
    assert_eq!(frame(denied, c, Some(c))?, Err(Refusal::ReadOnly));
    let revoked = draw(&mut bob, "Never delivered")?;
    assert_eq!(frame(revoked.clone(), b, None)?, Err(Refusal::Close));
    assert_eq!(
        frame(revoked, b, Some(access(2, Role::View)))?,
        Err(Refusal::Close)
    );
    assert!(!gate::can_deliver(b, None));
    assert_eq!(server.seq(), 2);
    Ok(())
}
