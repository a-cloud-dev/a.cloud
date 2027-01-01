use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::error::{PluginError, Result};
use crate::ids::is_free_id;
use crate::package::{require_public_key, verify_signature};

const PURPOSE: &str = "acloud-key-v1";
const KEY_LENGTH: usize = 64;
const MOST: usize = 2_000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorSignature {
    pub key: String,
    pub signature: String,
}

impl AuthorSignature {
    pub fn verify(&self, package: &[u8]) -> Result<()> {
        if !is_plain_key(&self.key) {
            return Err(PluginError::InvalidSignature(
                "the key of the author is not 64 small hex characters".to_owned(),
            ));
        }
        verify_signature(package, &self.key, &self.signature)
    }
}

pub(super) fn or_unusable<'de, D: Deserializer<'de>>(
    found: D,
) -> std::result::Result<Option<AuthorSignature>, D::Error> {
    let written = Option::<Value>::deserialize(found)?;
    Ok(written.map(|written| serde_json::from_value(written).unwrap_or_default()))
}

pub(super) fn each_readable<'de, D: Deserializer<'de>>(
    found: D,
) -> std::result::Result<Vec<KeyChange>, D::Error> {
    let written = match Value::deserialize(found)? {
        Value::Array(written) => written,
        other => vec![other],
    };
    let read = |one: Value| {
        let id = one["id"].as_str().unwrap_or("?").to_owned();
        serde_json::from_value(one).unwrap_or_else(|_| KeyChange {
            id,
            ..KeyChange::default()
        })
    };
    Ok(written.into_iter().map(read).collect())
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyChange {
    pub id: String,
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    #[serde(
        default,
        rename = "replacedByStore",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub replaced_by_store: bool,
}

impl KeyChange {
    #[must_use]
    pub fn signed_text(id: &str, from: &str, to: &str) -> String {
        format!("{PURPOSE}\n{id}\n{from}\n{to}")
    }

    #[must_use]
    pub fn is_sound(&self) -> bool {
        let Self { id, from, to, .. } = self;
        let names_two_keys = is_plain_key(from) && is_plain_key(to) && from != to;
        let is_backed = match (&self.signature, self.replaced_by_store) {
            (Some(signature), false) => {
                let text = Self::signed_text(id, from, to);
                verify_signature(text.as_bytes(), from, signature).is_ok()
            }
            (None, is_replaced) => is_replaced,
            (Some(_), true) => false,
        };
        is_free_id(id) && names_two_keys && is_backed
    }
}

fn is_plain_key(key: &str) -> bool {
    let is_plain = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
    key.len() == KEY_LENGTH && key.bytes().all(is_plain) && require_public_key(key).is_ok()
}

pub(super) const fn is_too_much(changes: &[KeyChange]) -> bool {
    changes.len() > MOST
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::SigningKey;
    use serde_json::json;

    use super::{AuthorSignature, KeyChange};
    use crate::package::sign_bytes;
    use crate::registry::RegistryIndex;

    fn signer(seed: u8) -> (SigningKey, String) {
        let signer = SigningKey::from_bytes(&[seed; 32]);
        let key = hex::encode(signer.verifying_key().to_bytes());
        (signer, key)
    }

    fn change(id: &str, from: u8, to: u8, by: u8) -> KeyChange {
        let (from, to) = (signer(from).1, signer(to).1);
        let text = KeyChange::signed_text(id, &from, &to);
        KeyChange {
            signature: Some(sign_bytes(text.as_bytes(), &signer(by).0)),
            id: id.to_owned(),
            from,
            to,
            replaced_by_store: false,
        }
    }

    #[test]
    fn the_signed_text_names_its_purpose_the_app_and_both_keys() {
        let text = KeyChange::signed_text("tides", "aa", "bb");
        assert_eq!(text, "acloud-key-v1\ntides\naa\nbb");
    }

    #[test]
    fn only_the_old_key_can_name_the_next_one() {
        let good = change("tides", 1, 2, 1);
        assert!(good.is_sound());
        let (_, third) = signer(3);
        let wrong = [
            change("tides", 1, 2, 2),
            change("tides", 1, 1, 1),
            KeyChange {
                id: "harbour".to_owned(),
                ..good.clone()
            },
            KeyChange {
                to: third.clone(),
                ..good.clone()
            },
            KeyChange {
                from: third,
                ..good.clone()
            },
            KeyChange {
                from: good.from.to_uppercase(),
                ..good.clone()
            },
            KeyChange {
                replaced_by_store: true,
                ..good.clone()
            },
            KeyChange {
                signature: None,
                ..good.clone()
            },
        ];
        for one in wrong {
            assert!(!one.is_sound(), "{one:?}");
        }
        let replaced = KeyChange {
            signature: None,
            replaced_by_store: true,
            ..good
        };
        assert!(replaced.is_sound());
    }

    #[test]
    fn a_change_that_is_not_sound_is_left_out_and_reported() {
        let forged = change("tides", 1, 2, 3);
        let index = RegistryIndex {
            key_changes: vec![forged, change("harbour", 1, 2, 1)],
            ..RegistryIndex::default()
        };

        let (sound, problems) = index.checked();

        assert_eq!(sound.key_changes, [change("harbour", 1, 2, 1)]);
        assert_eq!(
            problems,
            ["tides: the change of the author's key is not valid"]
        );
    }

    #[test]
    fn a_change_that_cannot_be_read_is_reported_and_spoils_nothing_else() {
        let good = change("harbour", 1, 2, 1);
        for wrong in [
            json!({ "id": "tides", "from": 7 }),
            json!("tides"),
            json!(null),
        ] {
            let written = json!({
                "packages": [], "keyChanges": [wrong, good],
                "withdrawn": [{ "id": "mail", "versions": "all", "action": "stop" }],
            });
            let index: RegistryIndex = serde_json::from_value(written).expect("an index");
            let (index, problems) = index.checked();
            assert_eq!(index.key_changes, std::slice::from_ref(&good));
            assert_eq!(index.withdrawn.len(), 1);
            assert_eq!(problems.len(), 1, "{problems:?}");
        }
        let no_list = json!({ "packages": [], "keyChanges": "tides" });
        let index: RegistryIndex = serde_json::from_value(no_list).expect("an index");
        assert_eq!(index.checked().1.len(), 1);
    }

    #[test]
    fn a_signature_holds_for_the_package_and_an_unreadable_one_spoils_only_its_app() {
        let (ada, key) = signer(1);
        let signed = AuthorSignature {
            signature: sign_bytes(b"package", &ada),
            key,
        };
        assert!(signed.verify(b"package").is_ok());
        assert!(signed.verify(b"another").is_err());
        let shouted = AuthorSignature {
            key: signed.key.to_uppercase(),
            ..signed.clone()
        };
        assert!(shouted.verify(b"package").is_err());

        let entry = |author: serde_json::Value| {
            json!({ "id": "tides", "name": "Tides", "version": "1.0.0", "downloadUrl": "",
                "sha256": "", "signatureEd25519": "", "authorSignature": author })
        };
        let written =
            json!({ "packages": [entry(json!(signed)), entry(json!("ada")), entry(json!(null))] });
        let index: RegistryIndex = serde_json::from_value(written).expect("an index");
        let found: Vec<_> = index
            .packages
            .into_iter()
            .map(|one| one.author_signature)
            .collect();
        assert_eq!(
            found,
            [Some(signed), Some(AuthorSignature::default()), None]
        );
        assert!(AuthorSignature::default().verify(b"package").is_err());
    }
}
