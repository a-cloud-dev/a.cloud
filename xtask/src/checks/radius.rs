use crate::error::Result;
use crate::repo::Repo;
use crate::report::{Findings, Violation};

const ROOT: &str = "server/resources";
const THEME: &str = "/ui/theme/";
const MAX_PX: u32 = 8;
const MAX_STEP: u32 = 2;

const ROUNDED_HINT: &str = "use the Tailwind theme radii `rounded-sm` (4px), `rounded-md` (6px), `rounded-lg` (8px) or `rounded-full` for circles; arbitrary radii are not part of the design.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = below(repo, ROOT)?;
    if findings.scanned == 0 {
        findings.skip("server/resources has no frontend source files yet");
    }
    Ok(findings)
}

pub fn run_plugin(repo: &Repo) -> Result<Findings> {
    below(repo, "")
}

fn below(repo: &Repo, root: &str) -> Result<Findings> {
    let mut findings = Findings::default();
    let files = repo.files(root, &["ts", "tsx", "css"])?;
    for file in files.iter().filter(|file| !file.rel.contains(THEME)) {
        findings.scanned += 1;
        for (index, line) in file.text.lines().enumerate() {
            if let Some(class) = rounded_class(line) {
                findings.push(Violation::new(
                    &file.rel,
                    index + 1,
                    format!("radius class `{class}` is not a theme value"),
                    ROUNDED_HINT,
                ));
            } else if line.contains("style=") && line.contains("borderRadius") {
                findings.push(Violation::new(
                    &file.rel,
                    index + 1,
                    "inline `borderRadius` in a style attribute".to_string(),
                    ROUNDED_HINT,
                ));
            } else if let Some(value) = radius_value(line)
                && too_round(value)
            {
                findings.push(Violation::new(
                    &file.rel,
                    index + 1,
                    format!("border radius `{}` is not a theme value", value.trim()),
                    "use the radius steps 0, 1 or 2 in sx, `var(--radius-sm)`, `var(--radius-md)` or `var(--radius-lg)` in CSS, or a value from `tokens.radius`; radii above 8px are not part of the design.",
                ));
            }
        }
    }
    Ok(findings)
}

fn rounded_class(line: &str) -> Option<&str> {
    let mut rest = line;
    while let Some(at) = rest.find("rounded") {
        let before = rest[..at].chars().last();
        let tail = &rest[at..];
        let end = tail
            .find(|c: char| c.is_whitespace() || matches!(c, '\'' | '"' | '`'))
            .unwrap_or(tail.len());
        let class = &tail[..end];
        let boundary =
            before.is_none_or(|c| c.is_whitespace() || matches!(c, '\'' | '"' | '`' | ':'));
        let size = class.rsplit('-').next().unwrap_or("");
        if boundary
            && (class.contains("-[")
                || class.contains("-(")
                || matches!(size, "xl" | "2xl" | "3xl" | "4xl"))
        {
            return Some(class);
        }
        rest = &tail[end.max(1)..];
    }
    None
}

fn radius_value(line: &str) -> Option<&str> {
    let at = line
        .find("borderRadius:")
        .map(|i| i + "borderRadius:".len())
        .or_else(|| {
            line.find("border-radius:")
                .map(|i| i + "border-radius:".len())
        })?;
    let rest = &line[at..];
    let end = rest.find([',', '}', ';']).unwrap_or(rest.len());
    Some(&rest[..end])
}

fn too_round(value: &str) -> bool {
    if value.contains("radius-pill") || value.contains("radius-xl") {
        return true;
    }
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit()
            || (i > 0
                && (bytes[i - 1].is_ascii_alphanumeric()
                    || bytes[i - 1] == b'-'
                    || bytes[i - 1] == b'.'))
        {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let number: u32 = value[start..i].parse().unwrap_or(u32::MAX);
        let tail = &value[i..];
        if tail.starts_with('%') || tail.starts_with('.') {
            continue;
        }
        let limit = if tail.starts_with("px") {
            MAX_PX
        } else {
            MAX_STEP
        };
        if number > limit {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    #[test]
    fn large_literals_in_features_fail_and_theme_steps_pass() {
        let dir = fixture(&[
            (
                "server/resources/js/features/a/A.tsx",
                "const a = { borderRadius: '12px' }\nconst b = { borderRadius: 3 }\nconst c = { borderRadius: 2, x: 1 }\nconst d = { borderRadius: '50%' }\nconst e = { borderRadius: '8px 8px 0 0' }\n",
            ),
            (
                "server/resources/js/features/a/a.module.css",
                ".a { border-radius: var(--radius-pill); }\n.b { border-radius: 16px; }\n.c { border-radius: var(--radius-md); }\n",
            ),
            (
                "server/resources/js/features/a/B.tsx",
                "<div className=\"rounded-[12px] p-2\" />\n<div className=\"rounded-md hover:rounded-lg\" />\n<div className=\"sm:rounded-xl\" />\n<div style={{ borderRadius: 4 }} />\nconst x = { borderRadius: 2 }\n<div className=\"rounded-full\" />\n",
            ),
            (
                "server/resources/js/ui/theme/x.ts",
                "const a = { borderRadius: 28 }\n",
            ),
        ]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        let found: Vec<(&str, usize)> = findings
            .violations
            .iter()
            .map(|v| (v.file.as_str(), v.line))
            .collect();
        assert_eq!(
            found,
            [
                ("server/resources/js/features/a/A.tsx", 1),
                ("server/resources/js/features/a/A.tsx", 2),
                ("server/resources/js/features/a/B.tsx", 1),
                ("server/resources/js/features/a/B.tsx", 3),
                ("server/resources/js/features/a/B.tsx", 4),
                ("server/resources/js/features/a/a.module.css", 1),
                ("server/resources/js/features/a/a.module.css", 2)
            ]
        );
    }
}
