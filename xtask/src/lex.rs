use proc_macro2::{Delimiter, TokenStream, TokenTree};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Ident(String),
    Punct(char),
    Literal(String),
    Open(char),
    Close(char),
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
}

impl Token {
    pub fn is_ident(&self, name: &str) -> bool {
        matches!(&self.kind, Kind::Ident(i) if i == name)
    }

    pub fn ident(&self) -> Option<&str> {
        match &self.kind {
            Kind::Ident(i) => Some(i),
            _ => None,
        }
    }

    pub fn is_punct(&self, c: char) -> bool {
        self.kind == Kind::Punct(c)
    }

    pub fn is_open(&self, c: char) -> bool {
        self.kind == Kind::Open(c)
    }

    pub fn string_value(&self) -> Option<String> {
        match &self.kind {
            Kind::Literal(text) => string_literal_value(text),
            _ => None,
        }
    }
}

pub fn string_literal_value(literal: &str) -> Option<String> {
    syn::parse_str::<syn::LitStr>(literal)
        .ok()
        .map(|lit| lit.value())
}

pub fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let stream: TokenStream = text.parse().map_err(|e| format!("cannot lex: {e}"))?;
    let mut out = Vec::new();
    flatten(stream, &mut out);
    Ok(out)
}

pub fn matching_close(tokens: &[Token], open_index: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, token) in tokens[open_index..].iter().enumerate() {
        match token.kind {
            Kind::Open(_) => depth += 1,
            Kind::Close(_) => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open_index + offset);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn after_colons(tokens: &[Token], index: usize) -> Option<usize> {
    let are_colons = tokens.get(index + 1)?.is_punct(':') && tokens.get(index + 2)?.is_punct(':');
    (are_colons && index + 3 < tokens.len()).then_some(index + 3)
}

fn flatten(stream: TokenStream, out: &mut Vec<Token>) {
    for tree in stream {
        match tree {
            TokenTree::Group(group) => {
                let (open, close) = delimiters(group.delimiter());
                if let Some(c) = open {
                    push(out, Kind::Open(c), group.span_open());
                }
                flatten(group.stream(), out);
                if let Some(c) = close {
                    push(out, Kind::Close(c), group.span_close());
                }
            }
            TokenTree::Ident(ident) => push(out, Kind::Ident(ident.to_string()), ident.span()),
            TokenTree::Punct(punct) => push(out, Kind::Punct(punct.as_char()), punct.span()),
            TokenTree::Literal(lit) => push(out, Kind::Literal(lit.to_string()), lit.span()),
        }
    }
}

fn push(out: &mut Vec<Token>, kind: Kind, span: proc_macro2::Span) {
    let range = span.byte_range();
    out.push(Token {
        kind,
        start: range.start,
        end: range.end,
    });
}

fn delimiters(delimiter: Delimiter) -> (Option<char>, Option<char>) {
    match delimiter {
        Delimiter::Parenthesis => (Some('('), Some(')')),
        Delimiter::Brace => (Some('{'), Some('}')),
        Delimiter::Bracket => (Some('['), Some(']')),
        Delimiter::None => (None, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_are_byte_offsets_into_each_file_separately() {
        let first = tokens("fn a() {}").unwrap();
        let second = tokens("\n\nfn b() {}").unwrap();
        assert_eq!(first[0].start, 0);
        assert_eq!(second[0].start, 2);
    }

    #[test]
    fn string_values_are_unescaped() {
        let toks = tokens(r#"x("/a\"b")"#).unwrap();
        let value = toks.iter().find_map(Token::string_value).unwrap();
        assert_eq!(value, "/a\"b");
    }

    #[test]
    fn matching_close_finds_the_paired_delimiter() {
        let toks = tokens("f(a, (b), c) d").unwrap();
        let open = toks.iter().position(|t| t.is_open('(')).unwrap();
        let close = matching_close(&toks, open).unwrap();
        assert_eq!(toks[close].kind, Kind::Close(')'));
        assert!(toks[close + 1].is_ident("d"));
    }
}
