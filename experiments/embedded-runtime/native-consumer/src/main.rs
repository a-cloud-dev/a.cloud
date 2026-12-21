use wstd::http::{Body, Error, Request, Response};

wit_bindgen::generate!({ path: "../wit-native", world: "native-consumer", generate_all });

use suite_fixture::projects_read::lookup::{self, ReadError};

#[wstd::http_server]
async fn main(request: Request<Body>) -> Result<Response<Body>, Error> {
    let (status, body) = match request.uri().path().trim_start_matches('/').parse() {
        Ok(id) => match lookup::read_issue(id) {
            Ok(issue) => (200, format!("{}:{}", issue.id, issue.title)),
            Err(ReadError::Denied) => (403, String::new()),
            Err(ReadError::NotFound) => (404, String::new()),
        },
        Err(_) => (400, String::new()),
    };
    Ok(Response::builder().status(status).body(body.into())?)
}
