pub const WHOLE_APP: &str = "app";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stopped {
    pub name: String,
    pub what: String,
    pub by: String,
    pub why: String,
    pub at: i64,
}

impl std::fmt::Display for Stopped {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let day = jiff::Timestamp::from_second(self.at)
            .map(|moment| moment.strftime("%-d %B %Y").to_string())
            .unwrap_or_default();
        let Self {
            name,
            what,
            by,
            why,
            ..
        } = self;
        let by = if by.is_empty() {
            "an administrator"
        } else {
            by
        };
        if what == WHOLE_APP {
            write!(formatter, "{name} was switched off")?;
        } else {
            write!(formatter, "{name} lost the permission {what}, taken away")?;
        }
        write!(
            formatter,
            " by {by} on {day}: '{why}'. An administrator must hand it back on its page first."
        )
    }
}
