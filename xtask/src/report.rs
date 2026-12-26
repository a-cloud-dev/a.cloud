use crate::repo::SourceFile;
use crate::text::line_of;
use std::io::{self, Write};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    pub file: String,
    pub line: usize,
    pub problem: String,
    pub fix: String,
}

impl Violation {
    pub fn new(
        file: impl Into<String>,
        line: usize,
        problem: impl Into<String>,
        fix: impl Into<String>,
    ) -> Self {
        Self {
            file: file.into(),
            line,
            problem: problem.into(),
            fix: fix.into(),
        }
    }
}

#[derive(Debug, Default)]
pub struct Findings {
    pub violations: Vec<Violation>,
    pub skipped: Vec<String>,
    pub warnings: Vec<String>,
    pub scanned: usize,
}

impl Findings {
    pub fn push(&mut self, violation: Violation) {
        self.violations.push(violation);
    }

    pub fn add(
        &mut self,
        file: impl Into<String>,
        line: usize,
        problem: impl Into<String>,
        fix: impl Into<String>,
    ) {
        self.push(Violation::new(file, line, problem, fix));
    }

    pub fn at(
        &mut self,
        file: &SourceFile,
        offset: usize,
        problem: impl Into<String>,
        fix: impl Into<String>,
    ) {
        self.add(&file.rel, line_of(&file.text, offset), problem, fix);
    }

    pub fn unreadable(&mut self, file: &str, message: &str, unknown: &str) {
        let problem = format!("{message}, so {unknown}");
        self.add(file, 1, problem, "fix the syntax error first");
    }

    pub fn skip(&mut self, reason: impl Into<String>) {
        self.skipped.push(reason.into());
    }

    pub fn warn(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }

    pub fn failed(&self) -> bool {
        !self.violations.is_empty()
    }
}

pub fn render(name: &str, findings: &Findings, out: &mut impl Write) -> io::Result<()> {
    let mut violations: Vec<&Violation> = findings.violations.iter().collect();
    violations.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    for v in &violations {
        writeln!(out, "{}:{}: [{name}] {}", v.file, v.line, v.problem)?;
        writeln!(out, "    fix: {}", v.fix)?;
    }
    for warning in &findings.warnings {
        writeln!(out, "WARN    {name}: {warning}")?;
    }
    for reason in &findings.skipped {
        writeln!(out, "SKIPPED {name}: {reason}")?;
    }
    if findings.failed() {
        writeln!(out, "FAIL    {name}: {} violation(s)", violations.len())
    } else {
        writeln!(out, "ok      {name}: {} file(s) checked", findings.scanned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rendered(findings: &Findings) -> String {
        let mut buffer = Vec::new();
        render("demo", findings, &mut buffer).unwrap();
        String::from_utf8(buffer).unwrap()
    }

    #[test]
    fn violations_print_file_line_rule_and_fix() {
        let mut findings = Findings::default();
        findings.push(Violation::new(
            "a/b.rs",
            7,
            "bad thing",
            "do the other thing",
        ));
        let text = rendered(&findings);
        assert!(text.starts_with("a/b.rs:7: [demo] bad thing\n    fix: do the other thing\n"));
        assert!(text.contains("FAIL    demo: 1 violation(s)"));
    }

    #[test]
    fn skipped_parts_are_loud_and_do_not_fail() {
        let mut findings = Findings::default();
        findings.skip("server/ does not exist yet");
        assert!(!findings.failed());
        assert!(rendered(&findings).contains("SKIPPED demo: server/ does not exist yet"));
    }

    #[test]
    fn violations_are_sorted_by_file_then_line() {
        let mut findings = Findings::default();
        findings.push(Violation::new("b.rs", 1, "x", "y"));
        findings.push(Violation::new("a.rs", 9, "x", "y"));
        findings.push(Violation::new("a.rs", 2, "x", "y"));
        let text = rendered(&findings);
        let first = text.find("a.rs:2").unwrap();
        let second = text.find("a.rs:9").unwrap();
        let third = text.find("b.rs:1").unwrap();
        assert!(first < second && second < third);
    }
}
