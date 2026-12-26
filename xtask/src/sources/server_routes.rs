use super::paths::{COMPOSITION_FILE, ROUTE_DIRS};
use crate::error::Result;
use crate::lex::{self, Token, matching_close};
use crate::repo::{Repo, SourceFile};
use crate::report::Findings;
use crate::text::line_of;

const LARAVEL_VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "options", "any"];
const REDIRECTS: &[&str] = &["redirect", "permanent_redirect"];
const AXUM_VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options"];

type Find = fn(&str, &str) -> std::result::Result<Vec<Registered>, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Handler {
    Path(Vec<String>),
    Closure,
    Inline,
}

#[derive(Clone, Debug)]
pub struct Registered {
    pub method: String,
    pub path: String,
    pub file: String,
    pub line: usize,
    pub handler: Handler,
    pub dynamic: bool,
}

pub fn registered(repo: &Repo, findings: &mut Findings) -> Result<Vec<Registered>> {
    let mut all = Vec::new();
    for dir in ROUTE_DIRS {
        for file in repo.files(dir, &["rs"])? {
            all.extend(known(&file, laravel, findings));
        }
    }
    Ok(all)
}

pub fn composed(repo: &Repo, findings: &mut Findings) -> Result<Vec<Registered>> {
    let Some(text) = repo.read(COMPOSITION_FILE)? else {
        return Ok(Vec::new());
    };
    let rel = COMPOSITION_FILE.to_owned();
    Ok(known(&SourceFile { rel, text }, axum, findings))
}

fn known(file: &SourceFile, find: Find, findings: &mut Findings) -> Vec<Registered> {
    findings.scanned += 1;
    find(&file.rel, &file.text).unwrap_or_else(|message| {
        findings.unreadable(&file.rel, &message, "its routes are not known");
        Vec::new()
    })
}

fn laravel(rel: &str, text: &str) -> std::result::Result<Vec<Registered>, String> {
    let tokens = lex::tokens(text)?;
    let prefixes = prefix_ranges(&tokens);
    let mut found = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let Some(name) = token.ident() else { continue };
        if index == 0 || !tokens[index - 1].is_punct('.') {
            continue;
        }
        let Some(mut reg) = laravel_call(&tokens, index, name) else {
            continue;
        };
        reg.file = rel.to_owned();
        reg.line = line_of(text, token.start);
        let mut variants = vec![String::new()];
        for (start, end, alternatives) in &prefixes {
            if !(*start < index && index < *end) {
                continue;
            }
            match alternatives {
                Some(options) => variants = combine(&variants, options),
                None => reg.dynamic = true,
            }
        }
        for prefix in variants {
            found.push(Registered {
                path: join_path(&prefix, &reg.path),
                ..reg.clone()
            });
        }
    }
    Ok(found)
}

fn combine(left: &[String], right: &[String]) -> Vec<String> {
    left.iter()
        .flat_map(|l| right.iter().map(move |r| format!("{l}{r}")))
        .collect()
}

fn join_path(prefix: &str, path: &str) -> String {
    if path == "/" && !prefix.is_empty() {
        prefix.to_owned()
    } else {
        format!("{prefix}{path}")
    }
}

fn laravel_call(tokens: &[Token], index: usize, name: &str) -> Option<Registered> {
    let open = tokens.get(index + 1)?.is_open('(');
    let uri = tokens.get(index + 2)?.string_value();
    if !open {
        return None;
    }
    let reg = |method: &str, path: String, handler: Handler| Registered {
        method: method.to_owned(),
        path,
        file: String::new(),
        line: 0,
        handler,
        dynamic: false,
    };
    if LARAVEL_VERBS.contains(&name) {
        let handler = handler_after(tokens, index + 3);
        return Some(reg(&name.to_uppercase(), uri?, handler));
    }
    if REDIRECTS.contains(&name) {
        return Some(reg("GET", uri?, Handler::Inline));
    }
    if name == "inertia" || name == "view" {
        return Some(reg("GET", uri?, Handler::Inline));
    }
    None
}

fn handler_after(tokens: &[Token], comma: usize) -> Handler {
    if !tokens.get(comma).is_some_and(|t| t.is_punct(',')) {
        return Handler::Closure;
    }
    let first = tokens.get(comma + 1);
    if first.is_some_and(|t| t.is_punct('|') || t.is_ident("async") || t.is_ident("move")) {
        return Handler::Closure;
    }
    let mut path = Vec::new();
    for token in &tokens[comma + 1..] {
        match token.ident() {
            Some(name) => path.push(name.to_owned()),
            None if token.is_punct(':') => {}
            None => break,
        }
    }
    Handler::Path(path)
}

type PrefixRange = (usize, usize, Option<Vec<String>>);

fn prefix_ranges(tokens: &[Token]) -> Vec<PrefixRange> {
    let mut ranges = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if !token.is_ident("prefix") || !tokens.get(index + 1).is_some_and(|t| t.is_open('(')) {
            continue;
        }
        let prefix = prefix_alternatives(tokens, index + 2);
        if let Some(range) = group_range(tokens, index + 2) {
            let body =
                function_reference(tokens, range).and_then(|name| function_body(tokens, &name));
            ranges.push((range.0, range.1, prefix.clone()));
            ranges.extend(body.map(|(open, close)| (open, close, prefix)));
        }
    }
    ranges
}

fn prefix_alternatives(tokens: &[Token], at: usize) -> Option<Vec<String>> {
    let token = tokens.get(at)?;
    if let Some(literal) = token.string_value() {
        return Some(vec![literal]);
    }
    let name = token.ident()?;
    let from = tokens[..at]
        .windows(3)
        .rposition(|w| w[0].is_ident("for") && w[1].is_ident(name) && w[2].is_ident("in"))?;
    let iterable = from + 3;
    let literals = literals_in(tokens, iterable).filter(|l| !l.is_empty());
    literals.or_else(|| constant_literals(tokens, tokens.get(iterable)?.ident()?))
}

fn constant_literals(tokens: &[Token], name: &str) -> Option<Vec<String>> {
    let at = tokens
        .windows(2)
        .position(|w| w[0].is_ident("const") && w[1].is_ident(name))?;
    let equals = at + tokens[at..].iter().position(|t| t.is_punct('='))?;
    literals_in(tokens, equals + 1)
}

fn literals_in(tokens: &[Token], mut at: usize) -> Option<Vec<String>> {
    if tokens.get(at)?.is_punct('&') {
        at += 1;
    }
    if !tokens.get(at)?.is_open('[') {
        return None;
    }
    let close = matching_close(tokens, at)?;
    Some(
        tokens[at..close]
            .iter()
            .filter_map(Token::string_value)
            .collect(),
    )
}

fn function_reference(tokens: &[Token], range: (usize, usize)) -> Option<String> {
    let inside = &tokens[range.0 + 1..range.1];
    match inside {
        [name] => name.ident().map(str::to_owned),
        _ => None,
    }
}

fn function_body(tokens: &[Token], name: &str) -> Option<(usize, usize)> {
    let at = tokens
        .windows(2)
        .position(|w| w[0].is_ident("fn") && w[1].is_ident(name))?;
    let open = at + tokens[at..].iter().position(|t| t.is_open('{'))?;
    Some((open, matching_close(tokens, open)?))
}

fn group_range(tokens: &[Token], from: usize) -> Option<(usize, usize)> {
    for (offset, token) in tokens[from..].iter().enumerate() {
        if token.is_punct(';') {
            return None;
        }
        if token.is_ident("group") && tokens.get(from + offset + 1)?.is_open('(') {
            let open = from + offset + 1;
            return Some((open, matching_close(tokens, open)?));
        }
    }
    None
}

fn axum(rel: &str, text: &str) -> std::result::Result<Vec<Registered>, String> {
    let tokens = lex::tokens(text)?;
    let mut found = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let is_route =
            token.is_ident("route") && tokens.get(index + 1).is_some_and(|t| t.is_open('('));
        let Some(path) = tokens.get(index + 2).and_then(Token::string_value) else {
            continue;
        };
        if !is_route {
            continue;
        }
        let close = matching_close(&tokens, index + 1).unwrap_or(tokens.len() - 1);
        let mut methods = axum_methods(&tokens[index + 3..close]);
        if methods.is_empty() {
            methods.push("ANY".to_owned());
        }
        for method in methods {
            found.push(Registered {
                method,
                path: path.clone(),
                file: rel.to_owned(),
                line: line_of(text, token.start),
                handler: Handler::Inline,
                dynamic: false,
            });
        }
    }
    Ok(found)
}

fn axum_methods(tokens: &[Token]) -> Vec<String> {
    tokens
        .windows(2)
        .filter_map(|pair| {
            let name = pair[0].ident()?;
            (AXUM_VERBS.contains(&name) && pair[1].is_open('(')).then(|| name.to_uppercase())
        })
        .collect()
}

pub fn matches(registered: &Registered, method: &str, path: &str) -> bool {
    let same_method = registered.method == "ANY" || registered.method == method;
    same_method
        && crate::sources::routes_toml::normalize(&registered.path)
            == crate::sources::routes_toml::normalize(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbs_prefix_groups_and_handlers_are_read() {
        let source = "pub fn routes(route: &mut Router) {\n    route.get(\"/files\", files::index);\n    route.prefix(\"/admin\").group(|route| {\n        route.post(\"/users\", users::store);\n    });\n    route.delete(\"/x/{id}\", async |id: i64| id);\n}\n";
        let regs = laravel("a.rs", source).unwrap();
        let shape: Vec<(&str, &str, usize)> = regs
            .iter()
            .map(|r| (r.method.as_str(), r.path.as_str(), r.line))
            .collect();
        assert_eq!(
            shape,
            [
                ("GET", "/files", 2),
                ("POST", "/admin/users", 4),
                ("DELETE", "/x/{id}", 6)
            ]
        );
        assert_eq!(
            regs[0].handler,
            Handler::Path(vec!["files".to_owned(), "index".to_owned()])
        );
        assert_eq!(regs[2].handler, Handler::Closure);
    }

    #[test]
    fn group_with_a_function_name_prefixes_that_functions_routes() {
        let source = "fn routes(route: &mut Router) { route.prefix(\"/admin\").middleware(A).group(admin); }\nfn admin(route: &mut Router) { route.get(\"/users\", u::index); }\n";
        let regs = laravel("a.rs", source).unwrap();
        assert_eq!(regs[0].path, "/admin/users");
    }

    #[test]
    fn slash_under_a_prefix_is_the_prefix_and_variable_prefixes_are_dynamic() {
        let source = "fn r(route: &mut Router, other: &str) { route.prefix(\"/admin\").group(a); route.prefix(other).group(b); }\nfn a(route: &mut Router) { route.get(\"/\", h::home); }\nfn b(route: &mut Router) { route.get(\"/status.php\", h::s); }\n";
        let regs = laravel("a.rs", source).unwrap();
        assert_eq!(regs[0].path, "/admin");
        assert!(!regs[0].dynamic);
        assert!(regs[1].dynamic);
    }

    #[test]
    fn prefixes_from_a_loop_over_a_constant_or_a_literal_array_are_resolved() {
        let source = "const ROOTS: [&str; 2] = [\"\", \"/index.php\"];\nfn r(route: &mut Router) { for root in ROOTS { route.prefix(root).group(p); } for root in [\"/ocs/v1.php\", \"/ocs/v2.php\"] { route.prefix(root).group(q); } }\nfn p(route: &mut Router) { route.get(\"/status.php\", h::s); }\nfn q(route: &mut Router) { route.get(\"/cloud/user\", h::u); }\n";
        let regs = laravel("a.rs", source).unwrap();
        let paths: Vec<&str> = regs.iter().map(|r| r.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "/status.php",
                "/index.php/status.php",
                "/ocs/v1.php/cloud/user",
                "/ocs/v2.php/cloud/user"
            ]
        );
        assert!(regs.iter().all(|r| !r.dynamic));
    }

    #[test]
    fn inertia_and_redirect_routes_are_get_registrations() {
        let source = "fn r(route: &mut Router) { route.inertia(\"/pricing\", \"Pricing\"); route.redirect(\"/\", \"/files\"); }\n";
        let regs = laravel("a.rs", source).unwrap();
        assert_eq!(regs[0].path, "/pricing");
        assert_eq!(regs[1].path, "/");
    }

    #[test]
    fn axum_routes_collect_methods_from_the_chain() {
        let source = "fn r() { Router::new().route(\"/remote.php/x\", get(a).propfind_like(b)).route(\"/y\", put(c).delete(d)); }\n";
        let regs = axum("a.rs", source).unwrap();
        let shape: Vec<(&str, &str)> = regs
            .iter()
            .map(|r| (r.method.as_str(), r.path.as_str()))
            .collect();
        assert_eq!(
            shape,
            [("GET", "/remote.php/x"), ("PUT", "/y"), ("DELETE", "/y")]
        );
    }

    #[test]
    fn matching_ignores_parameter_names_and_accepts_any() {
        let regs = laravel(
            "a.rs",
            "fn r(route: &mut Router) { route.any(\"/a/{x}\", h::f); }\n",
        )
        .unwrap();
        assert!(matches(&regs[0], "POST", "/a/{id}"));
        assert!(!matches(&regs[0], "POST", "/b/{id}"));
    }
}
