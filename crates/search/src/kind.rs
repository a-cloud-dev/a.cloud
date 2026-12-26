use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    File,
    Person,
    Plugin,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::File, Self::Person, Self::Plugin];

    pub const fn code(self) -> i16 {
        match self {
            Self::File => 1,
            Self::Person => 8,
            Self::Plugin => 9,
        }
    }

    pub fn from_code(code: i16) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Person => "person",
            Self::Plugin => "plugin",
        }
    }

    pub const fn plural(self) -> &'static str {
        match self {
            Self::File => "files",
            Self::Person => "people",
            Self::Plugin => "apps",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        match word.trim().to_lowercase().as_str() {
            "file" | "files" | "datei" | "dateien" | "dokument" | "document" => Some(Self::File),
            "person" | "people" | "personen" | "user" => Some(Self::Person),
            "plugin" | "plugins" | "app" | "apps" => Some(Self::Plugin),
            _ => None,
        }
    }

    pub const fn is_indexed(self) -> bool {
        !matches!(self, Self::Person)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ref {
    pub kind: Kind,
    pub id: i64,
}
