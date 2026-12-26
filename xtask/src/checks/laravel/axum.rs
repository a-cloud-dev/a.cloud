use super::AXUM_ALLOWLIST;
use crate::error::Result;
use crate::lex::{self, Token, after_colons, matching_close};
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::paths::{COMPOSITION_FILE, DOCS, ROUTES_DIR};
use crate::sources::routes_toml;
use crate::sources::server_routes::Registered;

const PROTOCOL_ROUTE_PREFIX: &str = "/remote.php";

pub fn check_composition(composition: &[Registered], findings: &mut Findings) {
    for reg in composition {
        let path_ok = reg.path.starts_with(PROTOCOL_ROUTE_PREFIX)
            || AXUM_ALLOWLIST
                .iter()
                .any(|(_, p, _)| routes_toml::normalize(p) == routes_toml::normalize(&reg.path));
        if !path_ok {
            findings.add(
                &reg.file,
                reg.line,
                format!("axum route {} is neither under {PROTOCOL_ROUTE_PREFIX} nor in the allowlist", reg.path),
                format!("register it with the Laravel router in {ROUTES_DIR}. A bypass needs evidence from the framework docs or source that it cannot do it, plus an entry with the reason in AXUM_ALLOWLIST in xtask/src/checks/laravel.rs. Framework docs: {DOCS}"),
            );
        }
    }
}

pub fn check_outside(repo: &Repo, findings: &mut Findings) -> Result<()> {
    for file in repo.files("server/src", &["rs"])? {
        if file.rel == COMPOSITION_FILE {
            continue;
        }
        let Ok(tokens) = lex::tokens(&file.text) else {
            continue;
        };
        for index in axum_router_uses(&tokens) {
            findings.at(&file, tokens[index].start,
                "axum::Router or axum routing used outside the composition file",
                format!("use the Laravel router (`route.get(...)`, `route.prefix(...).group(...)`) in {ROUTES_DIR}; axum routing belongs only in {COMPOSITION_FILE}. Framework docs: {DOCS}"),
            );
        }
    }
    Ok(())
}

fn axum_router_uses(tokens: &[Token]) -> Vec<usize> {
    let is_router = |token: &Token| token.is_ident("Router") || token.is_ident("routing");
    let mut found = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let Some(next) = after_colons(tokens, index).filter(|_| token.is_ident("axum")) else {
            continue;
        };
        let named = match matching_close(tokens, next) {
            Some(close) if tokens[next].is_open('{') => &tokens[next..close],
            _ => &tokens[next..=next],
        };
        if named.iter().any(is_router) {
            found.push(index);
        }
    }
    found
}
