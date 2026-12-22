#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("too many lines")]
    TooManyLines,
    #[error("a line has no colon")]
    NoColon,
    #[error("a line has no name")]
    NoName,
    #[error("components are nested too deeply")]
    TooDeep,
    #[error("END without BEGIN")]
    EndWithoutBegin,
    #[error("mismatched END")]
    MismatchedEnd,
    #[error("a property outside of a component")]
    OutsideComponent,
    #[error("not a complete object")]
    Incomplete,
}

pub type Result<T> = std::result::Result<T, Error>;
