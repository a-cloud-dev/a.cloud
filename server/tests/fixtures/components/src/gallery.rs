use exports::acloud::page::handler::{
    Answer, FileSource, Guest, Page, Presentation, ShownFile, Visit,
};

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../docs/platform-2/interfaces/page.wit",
        "wit-gallery",
    ],
    world: "vendor:gallery/gallery@1.0.0",
    generate_all,
});

struct Gallery;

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
        let files = if node.is_empty() {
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
            watch: Vec::new(),
        })
    }
}

export!(Gallery);
