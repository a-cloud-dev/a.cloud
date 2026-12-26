use std::fmt;

use sqlx::Postgres;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgTypeInfo, PgValueRef};

use acloud_base::secret::random_token;

pub(crate) const SCHEMA: &str = "plg_";
pub(crate) const OWNER: &str = "acl_o_";
pub(crate) const MIGRATOR: &str = "acl_m_";
pub(crate) const LOGIN: &str = "acl_l_";

const PREFIXES: [&str; 4] = [SCHEMA, OWNER, MIGRATOR, LOGIN];
const LENGTH: usize = 20;

#[derive(Debug, thiserror::Error)]
#[error("a schema or role of an app has a name that a.cloud never gives")]
pub(crate) struct UnfitName;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoreName(String);

impl StoreName {
    pub(crate) fn fresh(prefix: &str) -> Self {
        Self(format!("{prefix}{}", random_token(LENGTH).to_lowercase()))
    }

    pub(crate) fn parse(name: &str) -> Result<Self, UnfitName> {
        let is_ours = PREFIXES
            .iter()
            .filter_map(|prefix| name.strip_prefix(prefix))
            .any(|rest| {
                rest.len() == LENGTH
                    && rest
                        .bytes()
                        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            });
        if is_ours {
            Ok(Self(name.to_owned()))
        } else {
            Err(UnfitName)
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for StoreName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl sqlx::Type<Postgres> for StoreName {
    fn type_info() -> PgTypeInfo {
        <String as sqlx::Type<Postgres>>::type_info()
    }

    fn compatible(found: &PgTypeInfo) -> bool {
        <String as sqlx::Type<Postgres>>::compatible(found)
    }
}

impl<'r> sqlx::Decode<'r, Postgres> for StoreName {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        let name = <&str as sqlx::Decode<'r, Postgres>>::decode(value)?;
        Ok(Self::parse(name)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_just_made_is_read_again() {
        for prefix in PREFIXES {
            let made = StoreName::fresh(prefix);

            assert_eq!(StoreName::parse(made.as_str()).unwrap(), made);
        }
    }

    #[test]
    fn nothing_but_a_name_of_our_form_is_read() {
        let rest = "a".repeat(LENGTH);
        for name in [
            String::new(),
            "public".to_owned(),
            "postgres".to_owned(),
            format!("acl_s_{rest}"),
            format!("plg_{rest}a"),
            format!("plg_{}", &rest[1..]),
            format!("plg_{}A", &rest[1..]),
            format!("plg_{}é", &rest[2..]),
            format!("plg_{}\"", &rest[1..]),
            format!("plg_{rest}\" CASCADE; --"),
        ] {
            assert!(StoreName::parse(&name).is_err(), "{name}");
        }
    }
}
