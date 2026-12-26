use crate::error::Result;
use crate::lex::{self, Token};
use crate::repo::{Repo, SourceFile};
use crate::report::{Findings, Violation};
use crate::sources::paths::{DOCS, HANDLERS_DIR, ROUTE_DIRS};
use crate::sources::server_routes::{Handler, Registered};

pub fn check(repo: &Repo, routes: &[Registered], findings: &mut Findings) -> Result<()> {
    for dir in ROUTE_DIRS {
        for file in repo.files(dir, &["rs"])? {
            check_file(&file, routes, findings);
        }
    }
    Ok(())
}

fn check_file(file: &SourceFile, routes: &[Registered], findings: &mut Findings) {
    let imported = handler_modules(&file.text);
    for reg in routes.iter().filter(|r| r.file == file.rel) {
        let Handler::Path(path) = &reg.handler else {
            if reg.handler == Handler::Closure {
                findings.push(handler_violation(
                    reg,
                    "is a closure, not a function in the handlers directory",
                ));
            }
            continue;
        };
        let in_handlers = path.first().is_some_and(|first| imported.contains(first))
            || path.iter().any(|p| p == "handlers");
        if !in_handlers {
            findings.push(handler_violation(
                reg,
                "does not come from the handlers directory",
            ));
        }
    }
}

fn handler_violation(reg: &Registered, why: &str) -> Violation {
    Violation::new(
        &reg.file,
        reg.line,
        format!("the handler of {} {} {why}", reg.method, reg.path),
        format!(
            "write an async function in {HANDLERS_DIR}/<module>.rs, import the module with `use crate::http::handlers::<module>;` and register `{}::<function>`. Framework docs: {DOCS}",
            "<module>"
        ),
    )
}

fn handler_modules(text: &str) -> Vec<String> {
    let Ok(tokens) = lex::tokens(text) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if !token.is_ident("use") {
            continue;
        }
        let end = tokens[index..]
            .iter()
            .position(|t| t.is_punct(';'))
            .map_or(tokens.len(), |p| index + p);
        let statement = &tokens[index..end];
        if let Some(at) = statement.iter().position(|t| t.is_ident("handlers")) {
            names.extend(
                statement[at + 1..]
                    .iter()
                    .filter_map(Token::ident)
                    .map(str::to_owned),
            );
        }
    }
    names
}
