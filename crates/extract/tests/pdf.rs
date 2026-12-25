#![expect(clippy::expect_used)]

use std::path::{Path, PathBuf};

use acloud_extract::{Kind, extract_with};

const EXTRACTOR: &str = env!("CARGO_BIN_EXE_acloud-extract");
const WORDS: &str = include_str!("pdf/words.tsv");
const REFUSED: &str = "!";
const LIGATURES: [(&str, &str); 5] = [
    ("\u{fb03}", "ffi"),
    ("\u{fb04}", "ffl"),
    ("\u{fb00}", "ff"),
    ("\u{fb01}", "fi"),
    ("\u{fb02}", "fl"),
];

struct Sample {
    file: &'static str,
    with_pdf_extract: &'static str,
    now: &'static str,
}

fn samples() -> Vec<Sample> {
    WORDS
        .lines()
        .map(|line| {
            let mut columns = line.split('\t');
            let mut next = || columns.next().expect("three columns");
            Sample {
                file: next(),
                with_pdf_extract: next(),
                now: next(),
            }
        })
        .collect()
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pdf")
}

fn letters(words: &str) -> String {
    LIGATURES
        .iter()
        .fold(words.to_owned(), |text, (joined, apart)| {
            text.replace(joined, apart)
        })
        .split_whitespace()
        .collect()
}

#[tokio::test]
async fn every_generated_pdf_gives_the_listed_words() {
    for sample in samples() {
        let path = folder().join(sample.file);

        let found = extract_with(Path::new(EXTRACTOR), Kind::Pdf, &path).await;

        let words = found.map_or(REFUSED.to_owned(), |text| {
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        });
        assert_eq!(words, sample.now, "{}", sample.file);
    }
}

#[test]
fn no_letter_is_lost_against_pdf_extract() {
    for sample in samples() {
        assert_eq!(
            letters(sample.now),
            letters(sample.with_pdf_extract),
            "{}",
            sample.file
        );
    }
}

#[test]
fn every_generated_pdf_is_in_the_list() {
    let mut files: Vec<String> = std::fs::read_dir(folder())
        .expect("folder")
        .map(|entry| entry.expect("entry").file_name().display().to_string())
        .filter(|name| name.ends_with(".pdf"))
        .collect();
    files.sort();

    let listed: Vec<_> = samples().iter().map(|sample| sample.file).collect();
    assert_eq!(files, listed);
}
