#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trail {
    ByRoute {
        action: &'static str,
        object: &'static str,
    },
    ByCore {
        action: &'static str,
        refused_on: Option<&'static str>,
    },
    ByHandler {
        action: &'static str,
    },
    Nothing {
        why: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Route {
    pub table: &'static str,
    pub method: &'static str,
    pub path: &'static str,
    pub trail: Option<Trail>,
}

include!(concat!(env!("OUT_DIR"), "/routes.rs"));
