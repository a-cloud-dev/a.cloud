use std::collections::BTreeMap;
use std::io::{self, Read, Write};

use figcraft_collab::message::{decode, encode};
use figcraft_collab::{Access, ClientMsg, Journal, Limits, Outgoing, Server, SessionState};
use figcraft_format::{Loaded, load_bytes_with_versions, save_bytes_with_history};
use serde::Deserialize;
use serde_json::{Value, json};

const HEADER: usize = 4096;
const MAX_FILE: usize = 8 * 1024 * 1024;
const MAX_STATE: usize = 8 * 1024 * 1024;
const MAX_FRAME: usize = 2 * 1024 * 1024;
const MAX_PRESENCE: usize = 4096;
type Failure = Box<dyn std::error::Error>;

#[derive(Deserialize)]
struct Packet {
    op: String,
    #[serde(default)]
    role: Option<Access>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    peer: Option<u32>,
    #[serde(default)]
    parts: Vec<usize>,
}

fn read_exact_len(input: &mut impl Read, len: usize) -> io::Result<Vec<u8>> {
    let mut bytes = vec![0; len];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn read_packet(input: &mut impl Read) -> Result<Option<(Packet, Vec<Vec<u8>>)>, Failure> {
    let mut bytes = [0; 4];
    if input.read(&mut bytes[..1])? == 0 {
        return Ok(None);
    }
    input.read_exact(&mut bytes[1..])?;
    let len = usize::try_from(u32::from_be_bytes(bytes))?;
    if !(1..=HEADER).contains(&len) {
        return Err("invalid header length".into());
    }
    let packet: Packet = serde_json::from_slice(&read_exact_len(input, len)?)?;
    let caps: &[usize] = match &*packet.op {
        "init" => &[MAX_FILE, MAX_STATE],
        "join" | "receive" => &[MAX_FRAME],
        "leave" | "commit" | "abort" => &[],
        _ => return Err("unsupported host operation".into()),
    };
    if packet.parts.len() != caps.len() || packet.parts.iter().zip(caps).any(|(n, max)| n > max) {
        return Err("invalid packet parts".into());
    }
    let parts = packet
        .parts
        .iter()
        .map(|n| read_exact_len(input, *n))
        .collect::<io::Result<Vec<_>>>()?;
    Ok(Some((packet, parts)))
}

fn write_packet(out: &mut impl Write, mut meta: Value, parts: &[Vec<u8>]) -> Result<(), Failure> {
    meta["parts"] = json!(parts.iter().map(Vec::len).collect::<Vec<_>>());
    let json = serde_json::to_vec(&meta)?;
    if json.len() > HEADER {
        return Err("authority response header exceeded limit".into());
    }
    out.write_all(&u32::try_from(json.len())?.to_be_bytes())?;
    out.write_all(&json)?;
    for part in parts {
        out.write_all(part)?;
    }
    out.flush()?;
    Ok(())
}

fn ready(out: &mut impl Write, peer: Option<u32>, messages: Vec<Outgoing>) -> Result<(), Failure> {
    let mut frames = Vec::new();
    let mut deliveries = Vec::new();
    let mut size = 0usize;
    for message in messages {
        let (target, message) = match message {
            Outgoing::To(peer, item) => (json!({"to":"peer","peer":peer}), item),
            Outgoing::All(item) => (json!({"to":"all"}), item),
            Outgoing::Others(peer, item) => (json!({"to":"others","peer":peer}), item),
        };
        let frame = encode(&message)?;
        size = size
            .checked_add(frame.len())
            .ok_or("authority reply overflow")?;
        if frames.len() >= 64 || size > 16 * 1024 * 1024 {
            return Err("authority reply too large".into());
        }
        frames.push(frame);
        deliveries.push(target);
    }
    write_packet(
        out,
        json!({"status":"ready","peer":peer,"deliveries":deliveries}),
        &frames,
    )
}

struct Authority {
    server: Server,
    file: Loaded,
    peers: BTreeMap<u32, Access>,
    pending: Option<Vec<Outgoing>>,
}

impl Authority {
    fn open(native: &[u8], state: &[u8]) -> Result<Self, Failure> {
        if !native.starts_with(b"PK\x03\x04") {
            return Err("only native FigCraft archives can be opened".into());
        }
        let file = load_bytes_with_versions(native)?;
        if !file.issues.is_empty() || file.images_past_budget != 0 {
            return Err("native file requires repairs or exceeds archive budget".into());
        }
        let limits = Limits {
            max_message_bytes: MAX_FRAME,
            max_nodes: 100_000,
            max_peers: 32,
            max_changes: 8_000,
            max_log_batches: 128,
            max_log_changes: 64_000,
            max_log_bytes: MAX_FRAME,
            ..Limits::default()
        };
        if file.doc.node_count() > limits.max_nodes {
            return Err("native file exceeds node budget".into());
        }
        let mut server = if state.is_empty() {
            Server::new(file.doc.clone(), "", limits)
        } else {
            let state: SessionState = decode(state, MAX_STATE)?;
            Server::restore(state, "", limits)?
        };
        server.journaling(true);
        Ok(Self {
            server,
            file,
            peers: BTreeMap::new(),
            pending: None,
        })
    }

    fn join(&mut self, packet: Packet, data: &[u8], out: &mut impl Write) -> Result<(), Failure> {
        let (Some(role @ (Access::Edit | Access::View)), Ok(ClientMsg::Hello(mut hello))) =
            (packet.role, decode::<ClientMsg>(data, MAX_FRAME))
        else {
            return write_packet(out, json!({"status":"error","code":"join_refused"}), &[]);
        };
        hello.file.clear();
        hello.token.clear();
        hello.resume = None;
        hello.client_version = hello
            .client_version
            .split_ascii_whitespace()
            .filter(|word| word.len() <= 64)
            .filter(|word| {
                !matches!(
                    *word,
                    "signals" | "high-fives" | "hosting" | "branches" | "branch-versions"
                )
            })
            .take(32)
            .collect::<Vec<_>>()
            .join(" ");
        hello.name = packet.name.unwrap_or_default().chars().take(64).collect();
        hello.color = "#536FED".to_owned();
        match self.server.join_as(hello, role) {
            Ok((peer, replies)) => {
                self.peers.insert(peer, role);
                ready(out, Some(peer), replies)
            }
            Err(_) => write_packet(out, json!({"status":"error","code":"join_refused"}), &[]),
        }
    }

    fn receive(&mut self, peer: u32, data: &[u8], out: &mut impl Write) -> Result<(), Failure> {
        let (Some(role), Ok(message)) =
            (self.peers.get(&peer), decode::<ClientMsg>(data, MAX_FRAME))
        else {
            return write_packet(
                out,
                json!({"status":"error","code":"peer_frame_refused"}),
                &[],
            );
        };
        let allowed = match &message {
            ClientMsg::Changes { .. } => *role == Access::Edit,
            ClientMsg::Presence(_) => data.len() <= MAX_PRESENCE,
            ClientMsg::Ack { .. } | ClientMsg::Ping | ClientMsg::Images { .. } => true,
            _ => false,
        };
        if !allowed {
            return write_packet(
                out,
                json!({"status":"error","code":"peer_frame_refused"}),
                &[],
            );
        }
        let prior = self.server.seq();
        let replies = self.server.receive(peer, message);
        let seq = self.server.seq();
        let journal = self.server.take_journal();
        if seq == prior {
            return ready(out, None, replies);
        }
        if prior.checked_add(1) != Some(seq)
            || journal
                .iter()
                .filter(|item| matches!(item, Journal::Accepted(_)))
                .count()
                != 1
        {
            return Err("authority produced invalid sequence".into());
        }
        let native = save_bytes_with_history(
            self.server.document(),
            None,
            &self.file.versions,
            &self.file.branches,
        )?;
        let state = encode(&self.server.state()?)?;
        let journal = encode(&journal)?;
        if native.len() > MAX_FILE || state.len() > MAX_STATE || journal.len() > MAX_FRAME {
            return Err("authority durable commit exceeds byte budget".into());
        }
        self.pending = Some(replies);
        write_packet(
            out,
            json!({"status":"pending","seq":seq}),
            &[native, state, journal],
        )
    }

    fn handle(
        &mut self,
        packet: Packet,
        parts: &[Vec<u8>],
        output: &mut impl Write,
    ) -> Result<bool, Failure> {
        if packet.op == "abort" {
            return Ok(false);
        }
        if let Some(replies) = self.pending.take() {
            if packet.op != "commit" {
                return Err("authority expected durable commit or abort".into());
            }
            ready(output, None, replies)?;
            return Ok(true);
        }
        match packet.op.as_str() {
            "join" => self.join(packet, &parts[0], output)?,
            "receive" => self.receive(packet.peer.ok_or("missing peer")?, &parts[0], output)?,
            "leave" => {
                let peer = packet.peer.ok_or("missing peer")?;
                self.peers.remove(&peer);
                ready(output, None, self.server.leave(peer))?;
            }
            _ => return Err("unexpected authority operation".into()),
        }
        Ok(true)
    }
}

fn main() -> Result<(), Failure> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let Some((init, parts)) = read_packet(&mut input)? else {
        return Ok(());
    };
    if init.op != "init" {
        return Err("authority must be initialized once".into());
    }
    let mut authority = Authority::open(&parts[0], &parts[1])?;
    ready(&mut output, None, Vec::new())?;
    while let Some((packet, parts)) = read_packet(&mut input)? {
        if !authority.handle(packet, &parts, &mut output)? {
            break;
        }
    }
    Ok(())
}
