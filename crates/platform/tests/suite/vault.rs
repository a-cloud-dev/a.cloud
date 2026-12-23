use acloud_core::capabilities::sql::{SecretVault, VaultError};

pub struct TestVault;

impl SecretVault for TestVault {
    fn seal(&self, plain: &str) -> Result<String, VaultError> {
        Ok(format!("test:{}", plain.chars().rev().collect::<String>()))
    }

    fn open(&self, sealed: &str) -> Result<String, VaultError> {
        let reversed = sealed.strip_prefix("test:").ok_or(VaultError)?;
        Ok(reversed.chars().rev().collect())
    }
}
