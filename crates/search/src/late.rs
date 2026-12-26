use acloud_base::Error;

use crate::Kind;

#[derive(Default)]
pub struct Late {
    kinds: Vec<Kind>,
    failed: Vec<Kind>,
}

impl Late {
    pub fn add(&mut self, kind: Kind) {
        if !self.kinds.contains(&kind) {
            self.kinds.push(kind);
        }
    }

    pub fn failed(&mut self, kind: Kind, question: &str, error: &Error) {
        tracing::warn!(kind = kind.name(), question, %error, "a source of the search failed");
        self.failed.push(kind);
        self.add(kind);
    }

    pub fn join(&mut self, other: Self) {
        self.failed.extend(other.failed);
        for kind in other.kinds {
            self.add(kind);
        }
    }

    pub fn has_failed(&self, kind: Kind) -> bool {
        self.failed.contains(&kind)
    }

    pub fn into_kinds(self) -> Vec<Kind> {
        self.kinds
    }
}
