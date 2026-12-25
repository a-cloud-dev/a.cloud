use acloud_base::{Result, first_setting};
use acloud_core::Cloud;
use rand::Rng;
use rand::distr::Alphanumeric;

const SETTING: &str = "instance_id";
const PREFIX: &str = "oc";
const RANDOM_LENGTH: usize = 10;

fn generate() -> String {
    let random: String = rand::rng()
        .sample_iter(Alphanumeric)
        .take(RANDOM_LENGTH)
        .map(char::from)
        .map(|character| character.to_ascii_lowercase())
        .collect();
    format!("{PREFIX}{random}")
}

pub async fn instance_id(cloud: &Cloud) -> Result<String> {
    let mut tx = cloud.base.begin();
    let id = first_setting(&mut tx, SETTING, &generate()).await?;
    tx.commit().await?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_look_like_nextcloud_ones() {
        let id = generate();
        assert_eq!(id.len(), 12);
        assert!(id.starts_with("oc"));
        assert!(
            id.bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        );
        assert_ne!(id, generate());
    }
}
