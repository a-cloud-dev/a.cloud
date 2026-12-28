use crate::operators::tokens;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wording {
    pub names: String,
    pub text: String,
    pub phrases: String,
    pub unwanted: Option<String>,
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn quoted(words: &[String]) -> String {
    format!("\"{}\"", words.join(" "))
}

fn has(name: &[String], sought: &[String]) -> bool {
    name.windows(sought.len()).any(|part| part == sought)
}

fn is_whole_phrase(token: &str) -> bool {
    token.len() > 1 && token.starts_with('"') && token.ends_with('"')
}

impl Wording {
    pub fn of(text: &str) -> Self {
        let (mut names, mut texts) = (Vec::new(), Vec::new());
        let (mut phrases, mut unwanted) = (Vec::new(), Vec::new());
        for token in tokens(text) {
            let found = words(&token);
            if token.starts_with('-') {
                if !found.is_empty() {
                    unwanted.push(quoted(&found));
                }
                continue;
            }
            if is_whole_phrase(&token) && !found.is_empty() {
                names.push(found.join(" "));
                texts.push(quoted(&found));
                phrases.push(quoted(&found));
                continue;
            }
            let plain = token.replace('"', " ");
            names.push(plain.trim().to_owned());
            texts.push(plain.trim().to_owned());
        }
        Self {
            names: names.join(" ").trim().to_owned(),
            text: texts.join(" ").trim().to_owned(),
            phrases: phrases.join(" "),
            unwanted: (!unwanted.is_empty()).then(|| unwanted.join(" or ")),
        }
    }

    pub fn fits(&self, name: &str) -> bool {
        let name = words(name);
        let parts = |text: &str| -> Vec<Vec<String>> {
            let quotes = text.split('"').skip(1).step_by(2);
            quotes.map(words).collect()
        };
        parts(&self.phrases).iter().all(|part| has(&name, part))
            && !parts(self.unwanted.as_deref().unwrap_or_default())
                .iter()
                .any(|part| has(&name, part))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_phrases_and_unwanted_words_are_told_apart() {
        let wording = Wording::of("Otter \"cargo-bikes\" -launch -\"red door\" - e-mail");

        assert_eq!(wording.names, "Otter cargo bikes e-mail");
        assert_eq!(wording.text, "Otter \"cargo bikes\" e-mail");
        assert_eq!(wording.phrases, "\"cargo bikes\"");
        let unwanted = wording.unwanted.as_deref();
        assert_eq!(unwanted, Some("\"launch\" or \"red door\""));
    }

    #[test]
    fn a_phrase_that_is_still_being_typed_counts_as_words() {
        let wording = Wording::of("\"cargo bik");

        assert_eq!(wording.names, "cargo bik");
        assert_eq!(wording.text, "cargo bik");
        assert_eq!(wording.phrases, "");
    }

    #[test]
    fn a_name_fits_with_its_phrases_and_without_unwanted_words() {
        let wording = Wording::of("\"Ada Lovelace\" -guest");

        assert!(wording.fits("Dr. ada lovelace"));
        assert!(!wording.fits("Lovelace, Ada"));
        assert!(!wording.fits("Ada Lovelace (guest)"));
        assert!(wording.fits("Ada Lovelace, guests"));
        assert!(Wording::of("ada").fits("anything"));
    }
}
