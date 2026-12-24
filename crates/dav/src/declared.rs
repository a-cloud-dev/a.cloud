use std::future::Future;
use std::pin::Pin;

use acloud_core::plugins::PrincipalClaim;
use acloud_core::users::User;
use axum::http::request::Parts;

use crate::path::encode_path;
use crate::xml::write::escape_into;

pub type Claimed<'a> = Pin<Box<dyn Future<Output = Vec<PrincipalClaim>> + Send + 'a>>;

pub trait Discovery: Send + Sync {
    fn claims<'a>(&'a self, user: &'a User, parts: &'a Parts) -> Claimed<'a>;
}

pub(crate) struct Declared {
    namespace: String,
    name: String,
    pub element: String,
}

impl Declared {
    pub(crate) fn is(&self, namespace: &str, name: &str) -> bool {
        self.namespace == namespace && self.name == name
    }
}

fn href(template: &str, user: &User) -> Option<String> {
    if template.contains("{email}") {
        return Some(template.replace("{email}", user.confirmed_email()?));
    }
    let name = encode_path("", std::slice::from_ref(&user.username));
    Some(template.replace("{user}", name.trim_start_matches('/')))
}

fn element(claim: &PrincipalClaim, user: &User) -> Option<String> {
    let hrefs = claim.hrefs.as_array()?;
    let mut out = format!("<{} xmlns=\"", claim.name);
    escape_into(&mut out, &claim.namespace);
    out.push_str("\">");
    for template in hrefs {
        out.push_str("<d:href>");
        escape_into(&mut out, &href(template.as_str()?, user)?);
        out.push_str("</d:href>");
    }
    out.push_str(&format!("</{}>", claim.name));
    Some(out)
}

pub(crate) fn declared(claims: &[PrincipalClaim], user: &User) -> Vec<Declared> {
    claims
        .iter()
        .filter_map(|claim| {
            Some(Declared {
                namespace: claim.namespace.clone(),
                name: claim.name.clone(),
                element: element(claim, user)?,
            })
        })
        .collect()
}
