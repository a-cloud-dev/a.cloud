use super::KeptKey;

pub(super) const WATCHED_BYTES: usize = 64 * 1024;
pub(super) const WATCHED_FOR_A_WORD: usize = 1024;
const SHORTEST_ANYWHERE: usize = 8;
const SHORTEST_WORD: usize = 4;

struct Form {
    bytes: Vec<u8>,
    is_word: bool,
}

pub(in crate::service) struct Echo {
    forms: Vec<Form>,
    held: Vec<u8>,
    before: Option<u8>,
    left: usize,
}

fn is_of_a_word(byte: &u8) -> bool {
    byte.is_ascii_alphanumeric() || *byte == b'_'
}

impl Form {
    fn new(text: String) -> Option<Self> {
        let bytes = text.into_bytes();
        let is_word = bytes.len() < SHORTEST_ANYWHERE;
        (bytes.len() >= SHORTEST_WORD).then_some(Self { bytes, is_word })
    }

    fn is_in(&self, held: &[u8], before: Option<u8>) -> bool {
        let length = self.bytes.len();
        let mut places = held.windows(length).enumerate();
        places.any(|(start, part)| {
            let previous = start.checked_sub(1).map_or(before, |at| Some(held[at]));
            let next = held.get(start + length);
            part == self.bytes
                && (!self.is_word
                    || !previous.as_ref().is_some_and(is_of_a_word)
                        && next.is_some_and(|byte| !is_of_a_word(byte)))
        })
    }

    fn begun_in(&self, held: &[u8]) -> Option<usize> {
        let undecided = self.bytes.len() - usize::from(!self.is_word);
        let most = held.len().min(undecided);
        (1..=most)
            .rev()
            .find(|count| held.ends_with(&self.bytes[..*count]))
    }
}

impl Echo {
    pub(in crate::service) fn new(answer: String, key: KeptKey) -> Self {
        Self {
            forms: [answer, key.0].into_iter().filter_map(Form::new).collect(),
            held: Vec::new(),
            before: None,
            left: WATCHED_BYTES,
        }
    }

    pub(in crate::service) const fn is_over(&self) -> bool {
        self.left == 0
    }

    pub(in crate::service) fn let_through(&mut self, bytes: Vec<u8>) -> Option<Vec<u8>> {
        self.held.extend_from_slice(&bytes);
        if self
            .forms
            .iter()
            .any(|form| form.is_in(&self.held, self.before))
        {
            return None;
        }
        self.left = self.left.saturating_sub(bytes.len());
        if WATCHED_BYTES - self.left >= WATCHED_FOR_A_WORD {
            self.forms.retain(|form| !form.is_word);
        }
        let begun = if self.is_over() { 0 } else { self.begun() };
        let kept = self.held.split_off(self.held.len() - begun);
        let passed = std::mem::replace(&mut self.held, kept);
        self.before = passed.last().copied().or(self.before);
        Some(passed)
    }

    fn begun(&self) -> usize {
        let begun = self
            .forms
            .iter()
            .filter_map(|form| form.begun_in(&self.held));
        begun.max().unwrap_or(0)
    }
}
