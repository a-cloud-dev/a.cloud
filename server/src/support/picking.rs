use acloud_base::{Error, Result};

const MAX_TYPES: usize = 20;
const MAX_TYPE: usize = 127;

pub fn wanted_kind(kind: &str) -> Result<Option<bool>> {
    match kind {
        "" | "both" => Ok(None),
        "file" => Ok(Some(false)),
        "folder" => Ok(Some(true)),
        _ => Err(Error::invalid("kind", "file, folder or both")),
    }
}

pub fn accepted_types(accept: &str) -> Result<Vec<String>> {
    let listed: Vec<&str> = accept.split(',').filter(|one| !one.is_empty()).collect();
    if listed.len() > MAX_TYPES {
        return Err(Error::invalid("accept", "at most 20 media types"));
    }
    if !listed.iter().all(|one| is_media_type(one)) {
        let reason = "media types such as image/* or text/plain";
        return Err(Error::invalid("accept", reason));
    }
    Ok(listed.into_iter().map(str::to_owned).collect())
}

fn is_media_type(media_type: &str) -> bool {
    let is_token = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|one| one.is_ascii_alphanumeric() || "!#$&^_.+-".contains(one))
    };
    media_type.len() <= MAX_TYPE
        && media_type
            .split_once('/')
            .is_some_and(|(major, minor)| is_token(major) && (minor == "*" || is_token(minor)))
}

#[cfg(test)]
mod tests {
    use super::{accepted_types, wanted_kind};

    #[test]
    fn media_types_are_taken_and_anything_else_is_refused() {
        assert_eq!(wanted_kind("file").unwrap(), Some(false));
        assert!(wanted_kind("link").is_err());
        assert_eq!(accepted_types("image/*,Text/x_y").unwrap().len(), 2);
        assert!(accepted_types("").unwrap().is_empty());
        for refused in ["*/*", "image", "image/", "a/b%", "a b/c", "a/b/c"] {
            assert!(accepted_types(refused).is_err(), "{refused}");
        }
        assert!(accepted_types(&"a/b,".repeat(21)).is_err());
    }
}
