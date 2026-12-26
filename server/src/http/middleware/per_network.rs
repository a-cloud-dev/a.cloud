use laravel::http::middleware::Throttle;
use laravel::http::{Middleware, Next, Request, Response};

const PER_MINUTE: u32 = 60;

pub struct PerNetwork(pub &'static str);

impl Middleware for PerNetwork {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let network = acloud_base::address_key(&request.ip().to_string());
        Throttle::per_minute(PER_MINUTE)
            .bucket(self.0)
            .by(network)
            .handle(request, next)
            .await
    }
}
