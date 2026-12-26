use acloud_files::properties::Property;

use crate::dav::files_row::FileRow;
use crate::dav::locks::LockView;
use crate::dav::render::{Ctx, Resource};
use crate::dav::xml::write::escape_into;

pub(crate) fn write_dead_property(out: &mut String, property: &Property, names_only: bool) {
    out.push('<');
    out.push_str(&property.name);
    out.push_str(" xmlns=\"");
    escape_into(out, &property.namespace);
    if names_only || property.value.is_empty() {
        out.push_str("\"/>");
        return;
    }
    out.push_str("\">");
    out.push_str(&property.value);
    out.push_str("</");
    out.push_str(&property.name);
    out.push('>');
}

pub(crate) fn lock_discovery(row: &FileRow<'_>, ctx: &Ctx<'_>, out: &mut String) {
    let mut href = String::new();
    row.write_href(&mut href);
    let href = href.trim_end_matches('/');
    let active: Vec<&LockView> = ctx
        .locks
        .iter()
        .filter(|lock| {
            lock.root_href.trim_end_matches('/') == href
                || (lock.is_infinite
                    && href
                        .strip_prefix(lock.root_href.trim_end_matches('/'))
                        .is_some_and(|rest| rest.starts_with('/')))
        })
        .collect();
    if active.is_empty() {
        out.push_str("<d:lockdiscovery/>");
        return;
    }
    out.push_str("<d:lockdiscovery>");
    for lock in active {
        out.push_str(&lock.xml);
    }
    out.push_str("</d:lockdiscovery>");
}
