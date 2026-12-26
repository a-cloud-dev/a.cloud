use acloud_base::searches::{PER_MINUTE, counter};
use laravel::http::middleware::Throttle;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::guard::Client;

#[middleware]
pub async fn limit_searches(
    Authenticated(client): Authenticated<Client>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let limit = Throttle::per_minute(PER_MINUTE).by(counter(client.user.id));
    limit.handle(request, next).await
}
