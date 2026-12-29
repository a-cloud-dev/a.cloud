use super::{Failure, KeptKey, SignInForm, Trust, room::Asked, sign_in::SignIn};

const MOST_MISSES: u8 = 3;

pub(super) struct Signing {
    is_verified: bool,
    misses: u8,
    talk: SignIn,
}

impl Signing {
    pub(super) const fn new() -> Self {
        Self {
            is_verified: false,
            misses: 0,
            talk: SignIn::new(),
        }
    }

    pub(super) fn encrypted(&mut self, trust: Trust) {
        self.is_verified = trust == Trust::Verified;
        self.talk.encrypted();
    }

    pub(super) fn said(&mut self, bytes: &[u8]) {
        self.talk.said(bytes);
    }

    pub(super) fn heard(&mut self, bytes: &[u8]) {
        self.talk.heard(bytes);
    }

    pub(super) fn admits(&self, asked: &Asked) -> Result<(), Failure> {
        let is_right = self.is_verified && self.talk.awaits(asked.form());
        is_right.then_some(()).ok_or(Failure::Invalid)
    }

    pub(super) fn missed(&mut self) {
        self.misses += 1;
        if self.misses == MOST_MISSES {
            self.talk.end();
        }
    }

    pub(super) fn answer(&mut self, form: &SignInForm, key: &KeptKey) -> Vec<u8> {
        self.talk.end();
        format!("{}\r\n", form.answer(key)).into_bytes()
    }
}
