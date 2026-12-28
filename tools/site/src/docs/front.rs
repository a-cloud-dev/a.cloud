use crate::error::{Error, Result};

const FENCE: &str = "---\n";

#[derive(Default)]
pub struct Front {
    pub description: Option<String>,
    pub app: Option<String>,
}

pub fn split(text: &str) -> Result<(Front, &str)> {
    let Some(rest) = text.strip_prefix(FENCE) else {
        return Ok((Front::default(), text));
    };
    let (head, body) = rest
        .split_once(&format!("\n{FENCE}"))
        .ok_or_else(|| Error::new("the front matter has no end"))?;
    let mut front = Front::default();
    for line in head.lines() {
        match line.split_once(": ") {
            Some(("description", said)) => front.description = Some(said.trim().to_owned()),
            Some(("app", said)) => front.app = Some(said.trim().to_owned()),
            _ => return Err(Error::about("unknown front matter", line)),
        }
    }
    Ok((front, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_is_read_and_what_is_unknown_is_refused() {
        let (front, body) = split("---\ndescription: Short\napp: notes\n---\n# A\n").unwrap();

        assert_eq!(front.description.as_deref(), Some("Short"));
        assert_eq!(front.app.as_deref(), Some("notes"));
        assert_eq!(body, "# A\n");
        assert!(split("---\nauthor: b\n---\n").is_err());
        assert!(split("---\ndescription: b\n").is_err());
    }
}
