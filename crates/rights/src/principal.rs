#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Principal {
    User(i64),
    Service(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub scope: String,
    pub generation: i64,
    pub tenant: String,
    pub plugin: String,
    pub digest: String,
    pub principal: Principal,
    pub agent_key: Option<i64>,
    pub is_unattended: bool,
}
