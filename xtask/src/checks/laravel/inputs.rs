use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::paths::FRAMEWORK_DIRS;

const INPUT_ATTRIBUTE: &str = "#[laravel::input]";
const FIX: &str = "the framework turns an empty text field into null before deserializing, so a plain `String` refuses \"\" as missing: mark it `#[validate(required...)]` if it must not be empty, otherwise make it `Option<String>` and use `.as_deref().unwrap_or_default()`.";

pub fn check(repo: &Repo, findings: &mut Findings) -> Result<()> {
    for dir in FRAMEWORK_DIRS {
        check_dir(repo, dir, findings)?;
    }
    Ok(())
}

fn check_dir(repo: &Repo, dir: &str, findings: &mut Findings) -> Result<()> {
    for file in repo.files(dir, &["rs"])? {
        for (line, field) in optional_text_fields(&file.text) {
            findings.add(
                &file.rel,
                line,
                format!("input field `{field}` is a `String` without `required`, so an empty value is refused"),
                FIX,
            );
        }
    }
    Ok(())
}

fn optional_text_fields(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if lines[index].trim() == INPUT_ATTRIBUTE {
            index = scan_struct(&lines, index + 1, &mut found);
        } else {
            index += 1;
        }
    }
    found
}

fn scan_struct(lines: &[&str], start: usize, found: &mut Vec<(usize, String)>) -> usize {
    let Some(open) = (start..lines.len()).find(|&at| lines[at].contains("struct ")) else {
        return lines.len();
    };
    let mut is_required = false;
    for (at, raw) in lines.iter().enumerate().skip(open + 1) {
        let line = raw.trim();
        if line.starts_with('}') {
            return at + 1;
        }
        if line.starts_with("#[") {
            is_required |= line.contains("required");
            continue;
        }
        if let Some(field) = plain_string_field(line)
            && !is_required
        {
            found.push((at + 1, field.to_owned()));
        }
        if line.ends_with(',') {
            is_required = false;
        }
    }
    lines.len()
}

fn plain_string_field(line: &str) -> Option<&str> {
    let declaration = line.strip_suffix(',')?;
    let (name, kind) = declaration.split_once(':')?;
    if kind.trim() != "String" {
        return None;
    }
    let name = name.trim();
    let name = name.rsplit(' ').next().unwrap_or(name);
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::optional_text_fields;

    #[test]
    fn plain_strings_without_required_are_found() {
        let text = "#[laravel::input]\n#[validate(authenticated)]\npub struct NewMeeting {\n    #[serde(default)]\n    #[validate(max_length(120))]\n    title: String,\n    lobby: bool,\n}\n";
        assert_eq!(optional_text_fields(text), vec![(6, "title".to_owned())]);
    }

    #[test]
    fn required_strings_and_optional_text_pass() {
        let text = "#[laravel::input]\npub struct Space {\n    #[validate(required.message(\"required\"), max_length(10))]\n    pub key: String,\n    pub description: Option<String>,\n    pub tags: Vec<String>,\n}\n";
        assert!(optional_text_fields(text).is_empty());
    }

    #[test]
    fn structs_without_the_input_attribute_are_ignored() {
        let text = "#[derive(Deserialize)]\npub struct Plain {\n    pub name: String,\n}\n";
        assert!(optional_text_fields(text).is_empty());
    }
}
