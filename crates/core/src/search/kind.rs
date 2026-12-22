use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    File,
    Wiki,
    Issue,
    Mail,
    Chat,
    Event,
    Contact,
    Person,
    Plugin,
}

pub const WIKI_SPACE_JOB: i16 = 20;
pub const PROJECT_JOB: i16 = 21;
pub const MAILBOX_JOB: i16 = 22;
pub const ROOM_JOB: i16 = 23;

impl Kind {
    pub const ALL: [Self; 9] = [
        Self::File,
        Self::Wiki,
        Self::Issue,
        Self::Mail,
        Self::Chat,
        Self::Event,
        Self::Contact,
        Self::Person,
        Self::Plugin,
    ];

    pub const fn code(self) -> i16 {
        match self {
            Self::File => 1,
            Self::Wiki => 2,
            Self::Issue => 3,
            Self::Mail => 4,
            Self::Chat => 5,
            Self::Event => 6,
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
            Self::Wiki => "wiki",
            Self::Issue => "issue",
            Self::Mail => "mail",
            Self::Chat => "chat",
            Self::Event => "event",
            Self::Contact => "contact",
            Self::Person => "person",
            Self::Plugin => "plugin",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        match word.trim().to_lowercase().as_str() {
            "file" | "files" | "datei" | "dateien" | "dokument" | "document" => Some(Self::File),
            "wiki" | "page" | "pages" | "seite" | "seiten" => Some(Self::Wiki),
            "issue" | "issues" | "ticket" | "tickets" | "vorgang" => Some(Self::Issue),
            "mail" | "mails" | "email" | "e-mail" => Some(Self::Mail),
            "chat" | "nachricht" | "message" => Some(Self::Chat),
            "event" | "events" | "termin" | "termine" | "appointment" => Some(Self::Event),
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
