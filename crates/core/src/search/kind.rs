use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    File,
    Mail,
    Contact,
    Person,
    Plugin,
}

pub const MAILBOX_JOB: i16 = 22;

impl Kind {
    pub const ALL: [Self; 5] = [
        Self::File,
        Self::Mail,
        Self::Contact,
        Self::Person,
        Self::Plugin,
    ];

    pub const fn code(self) -> i16 {
        match self {
            Self::File => 1,
            Self::Mail => 4,
            Self::Contact => 7,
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
            Self::Mail => "mail",
            Self::Contact => "contact",
            Self::Person => "person",
            Self::Plugin => "plugin",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        match word.trim().to_lowercase().as_str() {
            "file" | "files" | "datei" | "dateien" | "dokument" | "document" => Some(Self::File),
            "mail" | "mails" | "email" | "e-mail" => Some(Self::Mail),
            "contact" | "contacts" | "kontakt" | "kontakte" => Some(Self::Contact),
            "person" | "people" | "personen" | "user" => Some(Self::Person),
            "plugin" | "plugins" | "app" | "apps" => Some(Self::Plugin),
            _ => None,
        }
    }

    pub const fn is_indexed(self) -> bool {
        !matches!(self, Self::Person)
    }
}
