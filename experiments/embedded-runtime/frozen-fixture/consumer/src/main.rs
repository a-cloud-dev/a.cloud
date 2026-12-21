use wstd::http::{Body, Error, Request, Response};

wit_bindgen::generate!({ path: "../wit", world: "consumer", generate_all });

#[wstd::http_server]
async fn main(req: Request<Body>) -> Result<Response<Body>, Error> {
    let sku = req.uri().path().trim_start_matches('/').to_owned();
    let (status, body) = match vendor::catalog::inventory::quote(&sku) {
        Ok(price) => (200, format!("{}:{}", price.sku, price.cents)),
        Err(status) => (status, String::new()),
    };
    Ok(Response::builder().status(status).body(body.into())?)
}
