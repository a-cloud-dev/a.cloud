use exports::acloud::page::handler::{
    Answer, FileSource, Guest, Page, Presentation, ShownFile, Visit, Watch,
};

use crate::gallery::acloud::platform::types::Subject;

#[cfg(not(any(feature = "news", feature = "counted")))]
wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../docs/platform-2/interfaces/page.wit",
        "wit-gallery",
    ],
    world: "vendor:gallery/gallery@1.0.0",
    generate_all,
});
#[cfg(feature = "news")]
wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../docs/platform-2/interfaces/page.wit",
        "wit-gallery-news",
    ],
    world: "vendor:gallery/gallery@1.0.0",
    generate_all,
});

#[cfg(feature = "counted")]
wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../docs/platform-2/interfaces/page.wit",
        "../../../../docs/platform-2/interfaces/shell.wit",
        "wit-gallery-counted",
    ],
    world: "vendor:gallery/gallery@1.0.0",
    generate_all,
});

#[cfg(feature = "counted")]
impl exports::acloud::shell::contributions::Guest for Gallery {
    fn badge() -> Result<u32, String> {
        Ok(3)
    }

    fn agenda(
        _: i64,
        _: i64,
        _: u32,
    ) -> Result<Vec<exports::acloud::shell::contributions::AgendaEntry>, String> {
        Ok(Vec::new())
    }
}

#[cfg(feature = "news")]
fn touch(path: &str) {
    use crate::gallery::acloud::platform::live;

    let done = if path == "touch-all" {
        live::changed_all(&["1", "2"].map(list))
    } else if let Some(id) = path.strip_prefix("touch/") {
        live::changed(&list(id))
    } else {
        return;
    };
    if let Err(refused) = done {
        panic!("{refused:?}");
    }
}

#[cfg(feature = "counted")]
fn touch(path: &str) {
    use crate::gallery::acloud::platform::{authorization, live, notifications};

    let done = if let Some(id) = path.strip_prefix("touch/") {
        live::changed(&list(id))
    } else if let Some(id) = path.strip_prefix("person/") {
        live::changed(&Subject {
            kind: "person".to_owned(),
            id: id.to_owned(),
        })
    } else if let Some(ids) = path.strip_prefix("tell/") {
        let told: Vec<String> = ids.split(',').map(str::to_owned).collect();
        if authorization::register("room", "1").is_ok() {
            let read = ["read".to_owned()];
            let everyone = authorization::Grantee::Everyone;
            drop(authorization::grant("room", "1", &everyone, &read));
        }
        let notice = notifications::Notification {
            kind: "announced".to_owned(),
            about: vec![Subject {
                kind: "room".to_owned(),
                id: "1".to_owned(),
            }],
            path: "/".to_owned(),
            arguments: Vec::new(),
            key: None,
        };
        notifications::send(&told, &notice).map(drop)
    } else {
        return;
    };
    if let Err(refused) = done {
        panic!("{refused:?}");
    }
}

#[cfg(not(any(feature = "news", feature = "counted")))]
fn touch(_: &str) {}

struct Gallery;

fn list(id: &str) -> Subject {
    Subject {
        kind: "list".to_owned(),
        id: id.to_owned(),
    }
}

fn shown(key: &str, node: &str, presentation: Presentation) -> ShownFile {
    ShownFile {
        key: key.to_owned(),
        source: FileSource::File(node.to_owned()),
        presentation,
    }
}

impl Guest for Gallery {
    fn handle(visit: Visit) -> Answer {
        let node = visit.path.trim_start_matches('/');
        touch(node);
        let is_told = ["touch", "person", "tell"]
            .iter()
            .any(|word| node.starts_with(word));
        let files = if node.is_empty() || is_told {
            Vec::new()
        } else {
            vec![
                shown("file", node, Presentation::Inline),
                shown("save", node, Presentation::Download),
            ]
        };
        Answer::Page(Page {
            name: "gallery".to_owned(),
            props: format!("{{\"only\":{:?}}}", visit.only),
            files,
            watch: ["1", "2"]
                .map(|id| Watch {
                    about: list(id),
                    only: Vec::new(),
                })
                .to_vec(),
        })
    }
}

export!(Gallery);
