use crate::opener::acloud::platform::files;
use exports::acloud::page::handler::{Answer, Guest, Page, Visit};

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../docs/platform-2/interfaces/page.wit",
        "wit-opener",
    ],
    world: "vendor:opener/app@1.0.0",
    generate_all,
});

struct Opener;

impl Guest for Opener {
    fn handle(visit: Visit) -> Answer {
        if let Some(file) = visit.path.strip_prefix("/go/") {
            return Answer::Redirect(format!("/open/{file}"));
        }
        let file = visit.path.trim_start_matches("/open/");
        match files::get(file) {
            Ok(_) => Answer::Page(Page {
                name: "opened".to_owned(),
                props: "{}".to_owned(),
                files: Vec::new(),
                watch: Vec::new(),
            }),
            Err(_) => Answer::NotFound,
        }
    }
}

export!(Opener);
