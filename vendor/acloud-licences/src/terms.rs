const FITS_AGPL: [&str; 20] = [
    "0BSD",
    "AGPL-3.0-only",
    "AGPL-3.0-or-later",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "BSL-1.0",
    "CC0-1.0",
    "CDLA-Permissive-2.0",
    "GPL-3.0-or-later",
    "ISC",
    "LGPL-3.0-or-later",
    "MIT",
    "MIT-0",
    "MPL-2.0",
    "OFL-1.1",
    "PostgreSQL",
    "Unicode-3.0",
    "Unlicense",
    "Zlib",
];

fn words(expression: &str) -> Vec<String> {
    expression
        .replace('/', " OR ")
        .replace('(', " ( ")
        .replace(')', " ) ")
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

struct Reader {
    words: Vec<String>,
    at: usize,
}

impl Reader {
    fn next_is(&mut self, word: &str) -> bool {
        let is_next = self
            .words
            .get(self.at)
            .is_some_and(|next| next.eq_ignore_ascii_case(word));
        self.at += usize::from(is_next);
        is_next
    }

    fn any(&mut self) -> bool {
        let mut fits = self.all();
        while self.next_is("OR") {
            fits |= self.all();
        }
        fits
    }

    fn all(&mut self) -> bool {
        let mut fits = self.one();
        while self.next_is("AND") {
            fits &= self.one();
        }
        fits
    }

    fn one(&mut self) -> bool {
        if self.next_is("(") {
            let fits = self.any();
            return self.next_is(")") && fits;
        }
        let word = self.words.get(self.at).cloned().unwrap_or_default();
        self.at += 1;
        if self.next_is("WITH") {
            self.at += 1;
        }
        FITS_AGPL.contains(&word.trim_end_matches('+'))
    }
}

pub fn unfit(licence: &str) -> bool {
    let mut reader = Reader {
        words: words(licence),
        at: 0,
    };
    let fits = reader.any();
    !fits || reader.at < reader.words.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_fitting_choice_is_enough_and_every_joined_part_must_fit() {
        for fits in [
            "MIT",
            "MIT/Apache-2.0",
            "GPL-2.0-only OR BSD-3-Clause",
            "Apache-2.0 WITH LLVM-exception",
            "MPL-2.0+",
            "(MIT OR Apache-2.0) AND Unicode-3.0",
        ] {
            assert!(!unfit(fits), "{fits}");
        }
        for other in [
            "",
            "GPL-2.0-only",
            "MIT AND GPL-2.0-only",
            "BUSL-1.1",
            "MIT Apache-2.0",
            "UFL-1.0",
        ] {
            assert!(unfit(other), "{other}");
        }
    }
}
