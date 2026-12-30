use acloud_rights::zones::ClientAddress;
use acloud_runtime::{Caller, Press};
use axum::http::request::Parts;

const BY_HAND: &str = "x-plugin-by-hand";

pub(super) fn at_hand(caller: Caller, parts: &Parts) -> Caller {
    let is_marked = parts.headers.contains_key(BY_HAND) && !parts.method.is_safe();
    let address = parts.extensions.get::<ClientAddress>();
    let agent = parts.headers.get("user-agent");
    let by_hand = is_marked.then(|| Press {
        address: address.map_or_else(String::new, |address| address.0.clone()),
        agent: agent
            .and_then(|agent| agent.to_str().ok())
            .unwrap_or_default()
            .to_owned(),
    });
    Caller { by_hand, ..caller }
}

#[cfg(test)]
mod tests {
    use axum::http::Request;

    use super::*;
    use crate::http::handlers::plugin_api::caller_of;

    fn press(method: &str, header: &str) -> Option<Press> {
        let request = Request::builder()
            .method(method)
            .header(header, "1")
            .header("user-agent", "a browser")
            .extension(ClientAddress("198.51.100.7".to_owned()))
            .body(())
            .expect("a request");
        let trust = acloud_rights::zones::trust_in_zone(&Default::default(), "vpn");
        at_hand(caller_of(7, &trust), &request.into_parts().0).by_hand
    }

    #[test]
    fn a_press_brings_the_address_and_the_browser_it_came_from() {
        let pressed = Press {
            address: "198.51.100.7".to_owned(),
            agent: "a browser".to_owned(),
        };

        assert_eq!(press("POST", BY_HAND), Some(pressed));
        assert_eq!(press("GET", BY_HAND), None);
        assert_eq!(press("POST", "x-other"), None);
    }
}
