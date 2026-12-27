use acloud_base::searches::{PER_MINUTE, counter};
use laravel::http::middleware::Throttle;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::support::Account;

#[middleware]
pub async fn limit_searches(
    Authenticated(account): Authenticated<Account>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let limit = Throttle::per_minute(PER_MINUTE).by(counter(account.user.id));
    limit.handle(request, next).await
}
