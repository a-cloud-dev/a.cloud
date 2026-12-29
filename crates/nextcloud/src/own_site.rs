use laravel::http::{Method, Next, Request, Response, middleware};

const WRITES_THOUGH_READ: &str = "/core/getapppassword";

#[middleware]
pub async fn refuse_writes_of_other_sites(
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if is_foreign(&request) && writes(&request) {
        return Err(laravel::abort(403));
    }
    Ok(next.run(request).await)
}

fn is_foreign(request: &Request) -> bool {
    if let Some(site) = request.header("sec-fetch-site") {
        return matches!(site, "cross-site" | "same-site");
    }
    request
        .header("origin")
        .is_some_and(|origin| !is_origin_of(origin, &laravel::config().app.url))
}

fn is_origin_of(origin: &str, url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or_default();
    let usual_port = if scheme == "https" { ":443" } else { ":80" };
    let authority = authority.strip_suffix(usual_port).unwrap_or(authority);
    origin.eq_ignore_ascii_case(&format!("{scheme}://{authority}"))
}

fn writes(request: &Request) -> bool {
    let reads = [Method::GET, Method::HEAD, Method::OPTIONS].contains(request.method());
    !reads || request.path().ends_with(WRITES_THOUGH_READ)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_origin_of_an_address_has_no_path_and_no_usual_port() {
        assert!(is_origin_of(
            "https://cloud.test",
            "https://Cloud.test:443/sub/"
        ));
        assert!(is_origin_of(
            "http://cloud.test:8080",
            "http://cloud.test:8080"
        ));
        assert!(!is_origin_of("http://cloud.test", "https://cloud.test"));
        assert!(!is_origin_of(
            "https://cloud.test.evil",
            "https://cloud.test"
        ));
        assert!(!is_origin_of("null", "https://cloud.test"));
    }
}
