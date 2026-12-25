use std::collections::HashMap;

use sqlx::PgConnection;

use crate::{Result, Tx, unmoved};

pub async fn settings(c: &mut PgConnection, keys: &[&str]) -> Result<HashMap<String, String>> {
    unmoved((c, keys))
}

pub async fn set_settings(tx: &mut Tx, values: &[(&str, &str)]) -> Result<()> {
    unmoved((tx, values))
}
