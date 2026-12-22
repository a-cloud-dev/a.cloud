#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Word,
    Quoted,
    Number,
    Text,
    Parameter,
    Symbol,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Token {
    pub(crate) kind: Kind,
    pub(crate) text: String,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

impl Token {
    pub(crate) fn is(&self, symbol: &str) -> bool {
        self.kind == Kind::Symbol && self.text == symbol
    }

    pub(crate) fn keyword(&self) -> Option<&str> {
        (self.kind == Kind::Word).then_some(self.text.as_str())
    }

    pub(crate) fn name(&self) -> Option<&str> {
        matches!(self.kind, Kind::Word | Kind::Quoted).then_some(self.text.as_str())
    }
}

const SYMBOLS: &[u8] = b"+-*/<>=~!@#%^&|?()[],.;:";
const OPERATORS: &[u8] = b"+-*/<>=~!@#%^&|?";

fn is_word_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn run(bytes: &[u8], from: usize, keep: impl Fn(u8) -> bool) -> usize {
    bytes[from..]
        .iter()
        .position(|byte| !keep(*byte))
        .map_or(bytes.len(), |length| from + length)
}

fn text_end(bytes: &[u8], from: usize) -> Result<usize, &'static str> {
    let mut at = from + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => return Err("a backslash in a text literal; use a parameter"),
            0 => return Err("a zero byte"),
            b'\'' if bytes.get(at + 1) == Some(&b'\'') => at += 2,
            b'\'' => return Ok(at + 1),
            _ => at += 1,
        }
    }
    Err("an unterminated text literal")
}

fn quoted_end(bytes: &[u8], from: usize) -> Result<usize, &'static str> {
    let end = run(bytes, from + 1, is_word);
    let is_closed = bytes.get(end) == Some(&b'"') && bytes.get(end + 1) != Some(&b'"');
    if end == from + 1 || !is_closed {
        return Err("a quoted name may only hold letters, digits and _");
    }
    Ok(end + 1)
}

fn symbol_end(bytes: &[u8], from: usize) -> Result<usize, &'static str> {
    if bytes[from] == b':' {
        return match bytes.get(from + 1) {
            Some(b':') => Ok(from + 2),
            _ => Err("a single colon"),
        };
    }
    if !OPERATORS.contains(&bytes[from]) {
        return Ok(from + 1);
    }
    let end = run(bytes, from, |byte| OPERATORS.contains(&byte));
    let operator = &bytes[from..end];
    if operator.windows(2).any(|two| two == b"--" || two == b"/*") {
        return Err("a comment");
    }
    Ok(end)
}

fn next(bytes: &[u8], at: usize) -> Result<(Kind, usize), &'static str> {
    let byte = bytes[at];
    if is_word_start(byte) {
        let end = run(bytes, at, is_word);
        let after = bytes.get(end..end + 2);
        let is_unicode_escape = end == at + 1
            && byte.eq_ignore_ascii_case(&b'u')
            && matches!(after, Some([b'&', b'\'' | b'"']));
        if is_unicode_escape || matches!(bytes.get(end), Some(b'\'' | b'"')) {
            return Err("a prefixed literal");
        }
        return Ok((Kind::Word, end));
    }
    match byte {
        b'0'..=b'9' => {
            let end = run(bytes, at, |b| is_word(b) || b == b'.');
            Ok((Kind::Number, end))
        }
        b'\'' => Ok((Kind::Text, text_end(bytes, at)?)),
        b'"' => Ok((Kind::Quoted, quoted_end(bytes, at)?)),
        b'$' => {
            let end = run(bytes, at + 1, |b| b.is_ascii_digit());
            let ends_a_word = bytes.get(end).is_some_and(|b| is_word(*b) || *b == b'$');
            if end == at + 1 || ends_a_word {
                return Err("a dollar quote");
            }
            Ok((Kind::Parameter, end))
        }
        _ if SYMBOLS.contains(&byte) => Ok((Kind::Symbol, symbol_end(bytes, at)?)),
        _ => Err("a character outside the accepted set"),
    }
}

pub(crate) fn tokens(statement: &str) -> Result<Vec<Token>, &'static str> {
    let bytes = statement.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if matches!(bytes[at], b' ' | b'\t' | b'\n' | b'\r') {
            at += 1;
            continue;
        }
        let (kind, end) = next(bytes, at)?;
        let raw = &statement[at..end];
        let text = match kind {
            Kind::Word => raw.to_ascii_lowercase(),
            Kind::Quoted => raw[1..raw.len() - 1].to_owned(),
            _ => raw.to_owned(),
        };
        found.push(Token {
            kind,
            text,
            start: at,
            end,
        });
        at = end;
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_what_could_be_read_two_ways() {
        for statement in [
            "SELECT 1 -- x",
            "SELECT 1 /* x */",
            "SELECT 1 +/* x */ 2",
            "SELECT E'a'",
            "SELECT U&'a'",
            "SELECT U&\"a\"",
            "SELECT $$a$$",
            "SELECT $a$x$a$",
            "SELECT 'a\\'",
            "SELECT \"a\"\"b\"",
            "SELECT 'open",
            "SELECT {d}",
            "SELECT :x",
            "SELECT `a`",
            "SELECT \u{a0}1",
        ] {
            assert!(tokens(statement).is_err(), "{statement}");
        }
    }

    #[test]
    fn keeps_text_and_lowers_words() {
        let found = tokens("SELECT 'A -- ; ü ''x', \"Ab\", $12::text").unwrap_or_default();
        let texts: Vec<&str> = found.iter().map(|t| t.text.as_str()).collect();

        assert_eq!(
            texts,
            [
                "select",
                "'A -- ; ü ''x'",
                ",",
                "Ab",
                ",",
                "$12",
                "::",
                "text"
            ]
        );
    }
}
