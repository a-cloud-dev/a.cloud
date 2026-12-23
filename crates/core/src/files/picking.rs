use crate::error::{Error, Result};

const MAX_TYPES: usize = 20;
const MAX_TYPE: usize = 127;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picking {
    folders: Option<bool>,
    types: Vec<String>,
}

impl Picking {
    pub fn parse(kind: &str, accept: &str) -> Result<Self> {
        let folders = match kind {
            "" | "both" => None,
            "file" => Some(false),
            "folder" => Some(true),
            _ => return Err(invalid("kind", "file, folder or both")),
        };
        let listed: Vec<&str> = accept.split(',').filter(|one| !one.is_empty()).collect();
        if listed.len() > MAX_TYPES {
            return Err(invalid("accept", "at most 20 media types"));
        }
        let types = listed.into_iter().map(pattern).collect::<Result<_>>()?;
        Ok(Self { folders, types })
    }

    pub(super) fn parts(&self) -> (Option<bool>, &[String]) {
        (self.folders, &self.types)
    }
}

fn pattern(media_type: &str) -> Result<String> {
    let is_token = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|one| one.is_ascii_alphanumeric() || "!#$&^_.+-".contains(one))
    };
    let parts = media_type.split_once('/').filter(|(major, minor)| {
        media_type.len() <= MAX_TYPE && is_token(major) && (*minor == "*" || is_token(minor))
    });
    let Some((major, minor)) = parts else {
        return Err(invalid(
            "accept",
            "media types such as image/* or text/plain",
        ));
    };
    let literal = |part: &str| part.to_ascii_lowercase().replace('_', "\\_");
    let minor = match minor {
        "*" => "%".to_owned(),
        exact => literal(exact),
    };
    Ok(format!("{}/{minor}", literal(major)))
}

fn invalid(field: &'static str, reason: &str) -> Error {
    Error::Invalid {
        field,
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::Picking;

    #[test]
    fn media_types_become_patterns_and_anything_else_is_refused() {
        let picking = Picking::parse("file", "image/*,Text/x_y").unwrap();

        assert_eq!(picking.parts().0, Some(false));
        assert_eq!(picking.parts().1, ["image/%", "text/x\\_y"]);
        assert_eq!(Picking::parse("", "").unwrap(), Picking::default());
        for refused in ["*/*", "image", "image/", "a/b%", "a b/c", "a/b/c"] {
            assert!(Picking::parse("", refused).is_err(), "{refused}");
        }
        assert!(Picking::parse("link", "").is_err());
        assert!(Picking::parse("", &"a/b,".repeat(21)).is_err());
    }
}
