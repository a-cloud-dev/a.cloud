use crate::Result;
use crate::collections::Role;
use acloud_ical::{Item, Node, Prop};

const KEEP: [&str; 12] = [
    "UID",
    "DTSTAMP",
    "DTSTART",
    "DTEND",
    "DURATION",
    "RRULE",
    "EXDATE",
    "RDATE",
    "RECURRENCE-ID",
    "SEQUENCE",
    "TRANSP",
    "STATUS",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Full,
    Masked,
    Hidden,
}

pub fn visibility(role: Role, class: &str) -> Visibility {
    match (role, class) {
        (Role::Owner, _) => Visibility::Full,
        (Role::Busy, _) | (_, "CONFIDENTIAL") => Visibility::Masked,
        (_, "PRIVATE") => Visibility::Hidden,
        _ => Visibility::Full,
    }
}

fn masked_event(node: &Node) -> Node {
    let mut copy = Node::new("VEVENT");
    for prop in node
        .props()
        .filter(|prop| KEEP.contains(&prop.name.as_str()))
    {
        copy.push(prop.clone());
    }
    copy.push(Prop::new("SUMMARY", &[], "Busy"));
    copy.push(Prop::new("CLASS", &[], "CONFIDENTIAL"));
    copy
}

pub fn mask(root: &Node) -> Node {
    let mut copy = Node::new("VCALENDAR");
    for prop in root.props() {
        copy.push(prop.clone());
    }
    for item in &root.items {
        if let Item::Node(node) = item {
            match node.name.as_str() {
                "VTIMEZONE" => copy.items.push(Item::Node(node.clone())),
                "VEVENT" => copy.items.push(Item::Node(masked_event(node))),
                _ => {}
            }
        }
    }
    copy
}

pub fn mask_text(data: &str) -> Result<String> {
    Ok(mask(&acloud_ical::parse(data)?).render())
}
