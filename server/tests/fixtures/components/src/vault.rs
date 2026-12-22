use self::acloud::platform::{authorization, identity};
use exports::vendor::worker::vault::Guest;

wit_bindgen::generate!({
    path: ["../../../../crates/platform/wit", "wit-worker"],
    world: "vendor:worker/keeper@1.0.0",
    generate_all,
});

struct Keeper;

impl Guest for Keeper {
    fn look(page: String) -> String {
        let actor = identity::current().map_or_else(|_| "nobody".to_owned(), |actor| actor.id);
        let target = authorization::ResourceRef {
            owner: "worker-vault".to_owned(),
            kind: "page".to_owned(),
            id: page.clone(),
        };
        let read = match authorization::check(&target, "read") {
            Ok(held) => held.to_string(),
            Err(_) => "denied".to_owned(),
        };
        let shares = match authorization::grants("page", &page) {
            Ok(found) => found.len().to_string(),
            Err(_) => "denied".to_owned(),
        };
        format!("{actor} read={read} shares={shares}")
    }
}

export!(Keeper);
