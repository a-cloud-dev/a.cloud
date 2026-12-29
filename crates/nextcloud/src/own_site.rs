use laravel::http::{Method, Next, Request, Response, middleware};

const WRITES_THOUGH_READ: &str = "/core/getapppassword";

#[middleware]
pub async fn refuse_writes_of_other_sites(
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let is_foreign = matches!(
        request.header("sec-fetch-site"),
        Some("cross-site" | "same-site")
    );
    if is_foreign && writes(&request) {
        return Err(laravel::abort(403));
    }
    Ok(next.run(request).await)
}

fn writes(request: &Request) -> bool {
    let reads = [Method::GET, Method::HEAD, Method::OPTIONS].contains(request.method());
    !reads || request.path().ends_with(WRITES_THOUGH_READ)
}
