use wstd::http::{Body, Error, Request, Response};

wit_bindgen::generate!({ path: "../wit", world: "native-consumer", generate_all });

use acloud::projects_read::lookup::{self, ReadError};

#[wstd::http_server]
async fn main(request: Request<Body>) -> Result<Response<Body>, Error> {
    let key = request.uri().path().trim_start_matches('/');
    let (status, body) = match lookup::read_issue(key) {
        Ok(issue) => (
            200,
            serde_json::json!({"key": issue.key, "summary": issue.summary, "resolved": issue.resolved}).to_string(),
        ),
        Err(ReadError::Denied) => (403, String::new()),
        Err(ReadError::NotFound) => (404, String::new()),
    };
    Ok(Response::builder().status(status).body(body.into())?)
}
