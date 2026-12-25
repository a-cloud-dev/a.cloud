use std::collections::BTreeMap;

use crate::{Result, Tx, unmoved};

#[derive(Clone, Debug)]
pub struct Notice<'a> {
    pub app: &'a str,
    pub kind: &'a str,
    pub title: &'a str,
    pub details: BTreeMap<String, String>,
    pub href: Option<&'a str>,
}

pub async fn notify(tx: &mut Tx, people: &[i64], notice: &Notice<'_>) -> Result<()> {
    unmoved((tx, people, notice))
}
