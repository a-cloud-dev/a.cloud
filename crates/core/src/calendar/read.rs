use crate::{Error, Result};
use acloud_ical::Node;

pub fn events(root: &Node) -> impl Iterator<Item = &Node> {
    root.nodes().filter(|node| node.name == "VEVENT")
}

pub fn master(root: &Node) -> Result<&Node> {
    events(root)
        .find(|node| node.get("RECURRENCE-ID").is_none())
        .or_else(|| events(root).next())
        .ok_or_else(|| Error::invalid("calendar-data", "the object has no event"))
}
