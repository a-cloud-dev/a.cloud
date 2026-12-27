use self::acloud::platform::{blobs, identity};
use exports::acloud::http::handler as http;
use exports::acloud::serve::handler::{
    AnswerBody, Content, Guest, Header, Request, Response,
};

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../crates/api/wit/acloud-serve",
        "../../../../crates/api/wit/acloud-http",
        "wit-served",
    ],
    world: "vendor:served/notes",
    generate_all,
});

const LARGE: usize = 3 * 1024 * 1024;
const MADE_PIECES: usize = 36;
const PIECE: usize = 256 * 1024;
const HEAVY: usize = 4 * 1024 * 1024;
const HOSTILE: [(&str, &str); 9] = [
    ("content-type", "text/javascript"),
    ("set-cookie", "taken=1"),
    ("refresh", "0; url=/logout"),
    ("service-worker-allowed", "/"),
    ("content-security-policy", "script-src *"),
    ("access-control-allow-origin", "*"),
    ("strict-transport-security", "max-age=0"),
    ("clear-site-data", "\"cookies\""),
    ("etag", "\"one\""),
];

struct Served;

impl Guest for Served {
    fn handle(request: Request) -> Response {
        match request.path.rsplit('/').next().unwrap_or_default() {
            "hostile" => response(200, HOSTILE.to_vec(), "self.taken = true".to_owned()),
            "page" => response(
                200,
                vec![("content-type", "text/html")],
                "<!doctype html><script>document.title='ran'</script>".to_owned(),
            ),
            "go" => response(302, vec![("location", &request.query)], String::new()),
            "slow" => response(200, Vec::new(), busy().to_string()),
            "large" => response(207, Vec::new(), "x".repeat(LARGE)),
            "heavy" => Response {
                status: 200,
                headers: Vec::new(),
                body: AnswerBody::Bytes(vec![b'h'; HEAVY]),
            },
            "made" => named(made()),
            "named" => named(request.query),
            _ => response(207, vec![("content-type", "text/plain")], echo(&request)),
        }
    }
}

fn made() -> String {
    let write = || {
        let upload = blobs::Upload::create("made.csv", "text/csv")?;
        for _ in 0..MADE_PIECES {
            upload.write(&[b'm'; PIECE])?;
        }
        blobs::Upload::finish(upload)
    };
    write().map(|blob| blob.id).unwrap_or_default()
}

fn named(id: String) -> Response {
    Response {
        status: 200,
        headers: Vec::new(),
        body: AnswerBody::Blob(id),
    }
}

impl http::Guest for Served {
    fn handle(request: http::Request) -> http::Response {
        let id = match request.path.as_str() {
            "/made" => made(),
            _ => request.query,
        };
        http::Response {
            status: 200,
            headers: Vec::new(),
            body: http::AnswerBody::Blob(id),
        }
    }
}

fn busy() -> u64 {
    (0..80_000_000).fold(0, |sum, step| std::hint::black_box(sum ^ step))
}

fn echo(request: &Request) -> String {
    let who = identity::current().map_or_else(|_| "nobody".to_owned(), |actor| actor.id);
    let body = match &request.body {
        Content::Text(text) => format!("text {} {text}", text.len()),
        Content::Bytes(bytes) => format!("bytes {}", bytes.len()),
        Content::Blob(blob) => format!("blob {}", blob.size),
    };
    let headers: String = request
        .headers
        .iter()
        .map(|header| format!("{}={}\n", header.name, header.value))
        .collect();
    format!(
        "{} {} {}\nwho {who}\n{headers}{body}",
        request.method, request.path, request.query
    )
}

fn response(status: u16, headers: Vec<(&str, &str)>, body: String) -> Response {
    let headers = headers
        .into_iter()
        .map(|(name, value)| Header {
            name: name.to_owned(),
            value: value.to_owned(),
        })
        .collect();
    Response {
        status,
        headers,
        body: AnswerBody::Text(body),
    }
}

export!(Served);
