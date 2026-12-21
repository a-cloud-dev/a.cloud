use wstd::http::{Body, Error, Request, Response};

wit_bindgen::generate!({ path: "../wit", world: "consumer", generate_all });

#[wstd::http_server]
async fn main(request: Request<Body>) -> Result<Response<Body>, Error> {
    let title = request
        .uri()
        .path()
        .trim_start_matches('/')
        .parse::<u32>()
        .ok()
        .and_then(suite_fixture::projects::lookup::title);
    let status = if title.is_some() { 200 } else { 404 };
    Ok(Response::builder()
        .status(status)
        .body(title.unwrap_or_default().into())?)
}
