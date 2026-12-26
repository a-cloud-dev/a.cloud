use crate::error::Result;
use crate::lex;
use crate::repo::Repo;
use crate::report::Findings;

const STANDARD_METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

pub struct Protocol {
    blob: Option<String>,
}

impl Protocol {
    pub fn load(repo: &Repo, findings: &mut Findings) -> Result<Self> {
        let mut blob = String::new();
        let mut any = false;
        for dir in ["server/src", "crates/dav/src", "crates/nextcloud/src"] {
            for file in repo.files(dir, &["rs"])? {
                any = true;
                for token in lex::tokens(&file.text).unwrap_or_default() {
                    match (token.string_value(), token.ident()) {
                        (Some(value), _) => blob.push_str(&value),
                        (_, Some(name)) => blob.push_str(name),
                        _ => {}
                    }
                    blob.push('\n');
                }
            }
        }
        if !any {
            findings.skip("server/src, crates/dav/src and crates/nextcloud/src do not exist yet, so protocol endpoints are unchecked");
        }
        Ok(Self {
            blob: any.then_some(blob),
        })
    }

    pub fn problem(&self, method: &str, path: &str) -> Option<String> {
        let blob = self.blob.as_ref()?;
        let segments = path
            .split('/')
            .filter(|s| !s.is_empty() && !s.starts_with('{'));
        let missing: Vec<&str> = segments.filter(|s| !blob.contains(*s)).collect();
        if !missing.is_empty() {
            return Some(format!(
                "protocol endpoint `{method} {path}` has no implementation mentioning {missing:?}"
            ));
        }
        (!STANDARD_METHODS.contains(&method) && !blob.contains(method))
            .then(|| format!("no implementation mentions method {method}"))
    }
}
