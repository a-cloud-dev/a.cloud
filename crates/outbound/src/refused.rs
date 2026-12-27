#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("the address is not a valid URL")]
    Invalid,
    #[error("use an https:// address")]
    Insecure,
    #[error("addresses on private or local networks are not accepted")]
    Inside,
    #[error("addresses with a user name or password are not accepted")]
    Credentials,
    #[error("the name could not be looked up")]
    Unresolved,
    #[error("nothing answered at the address")]
    Unanswered,
}
