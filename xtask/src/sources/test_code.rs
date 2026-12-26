use crate::lex::{Kind, Token, matching_close};

pub fn is_test_path(rel: &str) -> bool {
    rel.split('/').any(|part| part == "tests") || rel.ends_with("/tests.rs")
}

pub fn cfg_test_ranges(tokens: &[Token]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    for (index, window) in tokens.windows(7).enumerate() {
        let is_cfg_test = window[0].is_punct('#')
            && window[1].is_open('[')
            && window[2].is_ident("cfg")
            && window[3].is_open('(')
            && window[4].is_ident("test")
            && window[5].kind == Kind::Close(')')
            && window[6].kind == Kind::Close(']');
        let body = tokens[index + 7..].iter().position(|t| t.is_open('{'));
        if let (true, Some(offset)) = (is_cfg_test, body) {
            let open = index + 7 + offset;
            ranges.extend(matching_close(tokens, open).map(|close| (open, close)));
        }
    }
    ranges
}
