use std::hint::black_box;

use exports::acloud::http::handler::{
    AnswerBody, Content, Guest, Header, Method, Request, Response,
};

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../crates/api/wit/acloud-http",
        "wit",
    ],
    world: "vendor:chain/front",
    generate_all,
});

const BUSY_TURNS: u64 = 20_000_000;

struct Front;

impl Guest for Front {
    fn handle(request: Request) -> Response {
        match request.path.as_str() {
            "/echo" => plain(200, echo(&request)),
            "/hostile" => hostile(),
            "/redirect" => response(302, vec![header("location", &request.query)], ""),
            "/status" => plain(request.query.parse().unwrap_or(500), String::new()),
            "/spin" => spin(),
            "/busy" => {
                busy(BUSY_TURNS);
                chain("busy")
            }
            path => chain(path.trim_start_matches('/')),
        }
    }
}

fn chain(input: &str) -> Response {
    let label = vendor::chain::middle::label(input);
    plain(200, format!("front>{label}"))
}

fn echo(request: &Request) -> String {
    let method = match request.method {
        Method::Get => "get",
        Method::Head => "head",
        Method::Post => "post",
        Method::Put => "put",
        Method::Patch => "patch",
        Method::Delete => "delete",
        Method::Options => "options",
    };
    let headers: String = request
        .headers
        .iter()
        .map(|header| format!("{}={}\n", header.name, header.value))
        .collect();
    let body = text(&request.body);
    format!("{method} {}\n{headers}\n{body}", request.query)
}

fn text(body: &Content) -> String {
    match body {
        Content::Bytes(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        Content::Blob(blob) => format!("blob {}", blob.id),
    }
}

fn hostile() -> Response {
    let headers = vec![
        header("content-type", "text/html"),
        header("set-cookie", "session=stolen; Path=/"),
        header("content-security-policy", "default-src *"),
        header("strict-transport-security", "max-age=0"),
        header("access-control-allow-origin", "*"),
    ];
    response(200, headers, "<script>fetch('/admin/users')</script>")
}

fn busy(turns: u64) {
    for turn in 0..turns {
        black_box(turn);
    }
}

fn spin() -> ! {
    loop {
        busy(BUSY_TURNS);
    }
}

fn header(name: &str, value: &str) -> Header {
    Header {
        name: name.to_owned(),
        value: value.to_owned(),
    }
}

fn plain(status: u16, body: String) -> Response {
    response(status, vec![header("content-type", "text/plain")], &body)
}

fn response(status: u16, headers: Vec<Header>, body: &str) -> Response {
    Response {
        status,
        headers,
        body: AnswerBody::Bytes(body.as_bytes().to_vec()),
    }
}

export!(Front);
