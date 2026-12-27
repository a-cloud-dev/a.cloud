#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Watched {
    pub about: acloud_rights::resources::LiveSubject,
    pub only: Vec<String>,
}

#[derive(Debug, Default)]
pub struct ShownPage {
    pub name: String,
    pub props: String,
    pub files: Vec<ShownFile>,
    pub watch: Vec<Watched>,
}

#[derive(Debug)]
pub struct ShownFile {
    pub key: String,
    pub source: Source,
    pub presentation: Presentation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Blob(String),
    File(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    Inline,
    Thumbnail,
    Download,
}

#[derive(Debug)]
pub enum PageAnswer {
    Page(ShownPage),
    Redirect(String),
    Data(String),
    Done,
    Invalid(Vec<(String, String)>),
    NotFound,
    Denied,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Visit,
    Call,
}

pub fn logo_address(plugin: &str, sha256: &str) -> String {
    format!("/apps/{plugin}/logo/{sha256}")
}
