wit_bindgen::generate!({ path: "../wit", world: "provider", generate_all });

struct Projects;

impl exports::suite_fixture::projects::lookup::Guest for Projects {
    fn title(id: u32) -> Option<String> {
        (id == 7).then(|| "Projects provider canary".to_string())
    }
}

export!(Projects);
