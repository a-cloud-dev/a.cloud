use calcard::icalendar::ICalendar;

use acloud_ical::{Item, Node};

fn with_timezones(root: &mut Node) {
    let Ok(mut calendar) = ICalendar::parse(root.render()) else {
        return;
    };
    if calendar.add_missing_timezones() == 0 {
        return;
    }
    let Ok(parsed) = acloud_ical::parse(&calendar.to_string()) else {
        return;
    };
    let known: Vec<String> = root
        .nodes()
        .filter(|node| node.name == "VTIMEZONE")
        .filter_map(|node| node.text("TZID"))
        .collect();
    let index = root
        .items
        .iter()
        .position(|item| matches!(item, Item::Node(node) if node.name == "VEVENT"))
        .unwrap_or(root.items.len());
    let fresh: Vec<Node> = parsed
        .nodes()
        .filter(|node| {
            node.name == "VTIMEZONE" && node.text("TZID").is_some_and(|id| !known.contains(&id))
        })
        .cloned()
        .collect();
    for (offset, node) in fresh.into_iter().enumerate() {
        root.items.insert(index + offset, Item::Node(node));
    }
}

pub(super) fn finish(mut root: Node) -> String {
    with_timezones(&mut root);
    root.render()
}
