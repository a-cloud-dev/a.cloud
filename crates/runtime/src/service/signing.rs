use std::io;

use super::{
    Failure, KeptKey, SignInForm, Trust,
    room::Asked,
    sign_in::{Echo, SignIn},
};

const MOST_MISSES: u8 = 3;

pub(super) struct Signing {
    is_verified: bool,
    misses: u8,
    talk: SignIn,
    echo: Option<Echo>,
}

impl Signing {
    pub(super) const fn new() -> Self {
        Self {
            is_verified: false,
            misses: 0,
            talk: SignIn::new(),
            echo: None,
        }
    }

    pub(super) fn encrypted(&mut self, trust: Trust) {
        self.is_verified = trust == Trust::Verified;
        self.talk.encrypted();
    }

    pub(super) fn said(&mut self, bytes: &[u8]) {
        self.talk.said(bytes);
    }

    pub(super) fn heard(&mut self, bytes: Vec<u8>) -> io::Result<Vec<u8>> {
        self.talk.heard(&bytes);
        let Some(echo) = &mut self.echo else {
            return Ok(bytes);
        };
        let bytes = echo
            .let_through(bytes)
            .ok_or_else(|| io::Error::other("the other side repeated the key"))?;
        if echo.is_over() {
            self.echo = None;
        }
        Ok(bytes)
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

    pub(super) fn answer(&mut self, form: &SignInForm, key: KeptKey) -> Vec<u8> {
        self.talk.end();
        let answer = form.answer(&key);
        let line = format!("{answer}\r\n").into_bytes();
        self.echo = Some(Echo::new(answer, key));
        line
    }
}
