use laravel::http::{Next, Request, Response, middleware};
use laravel::session::Session;

use crate::identity::confirm;

#[middleware]
pub async fn confirmed(
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    confirm::require(&session)?;

    Ok(Box::pin(next.run(request)).await)
}
