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

#[cfg(not(feature = "news"))]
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
        let files = if node.is_empty() || node.starts_with("touch") {
            Vec::new()
        } else {
            vec![
                shown("file", node, Presentation::Inline),
                shown("save", node, Presentation::Download),
            ]
        };
        Answer::Page(Page {
            name: "gallery".to_owned(),
            props: "{}".to_owned(),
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
