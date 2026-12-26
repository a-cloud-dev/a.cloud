use hickory_resolver::TokioResolver;
use hickory_resolver::config::{NameServerConfig, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::proto::op::{Message, ResponseCode};
use hickory_resolver::proto::rr::Record;
use tokio::net::UdpSocket;

pub use hickory_resolver::proto::rr::rdata;
pub use hickory_resolver::proto::rr::{Name, RData, RecordType};

pub const TTL: u32 = 300;

pub type Zone = fn(&str, RecordType) -> Option<Vec<RData>>;

fn answered(zone: Zone, question: &[u8]) -> Option<Vec<u8>> {
    let asked = Message::from_vec(question).ok()?;
    let query = asked.queries.first()?.clone();
    let mut answer = asked.into_response();
    let name = query.name().to_lowercase().to_ascii();
    match zone(&name, query.query_type()) {
        None => answer.metadata.response_code = ResponseCode::ServFail,
        Some(found) => {
            for data in found {
                answer.add_answer(Record::from_rdata(query.name().clone(), TTL, data));
            }
        }
    }
    answer.to_vec().ok()
}

pub async fn resolver_of(zone: Zone) -> Result<TokioResolver, String> {
    let text = |error: &dyn std::fmt::Display| error.to_string();
    let socket = UdpSocket::bind("127.0.0.1:0")
        .await
        .map_err(|error| text(&error))?;
    let address = socket.local_addr().map_err(|error| text(&error))?;
    tokio::spawn(async move {
        let mut buffer = [0; 4096];
        while let Ok((length, from)) = socket.recv_from(&mut buffer).await {
            if let Some(answer) = buffer.get(..length).and_then(|asked| answered(zone, asked)) {
                let _sent = socket.send_to(&answer, from).await;
            }
        }
    });
    let mut server = NameServerConfig::udp(address.ip());
    for connection in &mut server.connections {
        connection.port = address.port();
    }
    let config = ResolverConfig::from_name_servers(vec![server]);
    TokioResolver::builder_with_config(config, TokioRuntimeProvider::default())
        .build()
        .map_err(|error| text(&error))
}
