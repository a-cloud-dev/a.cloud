use super::rows::*;
use crate::props::Known;
use crate::render::{Ctx, Resource};
use acloud_core::collections::{Collection, Head, Object};

fn collection() -> Collection {
    Collection {
        id: 1,
        owner_id: 1,
        uri: "work & play".to_owned(),
        display_name: "Work <1>".to_owned(),
        description: String::new(),
        color: String::new(),
        sync_seq: 7,
        changes_floor: 0,
        is_default: false,
        created_at: 0,
    }
}

fn render<R: Resource>(row: &R, prop: Known) -> Option<String> {
    let mut out = String::new();
    row.write_prop(prop, &Ctx::new("oc", None), &mut out)
        .then_some(out)
}

#[test]
fn address_books_describe_themselves_the_way_clients_expect() {
    let found = collection();
    let row = CollectionRow {
        collection: &found,
        base: "/b/",
        principal_href: "/p/",
        shared: None,
        invited: &[],
    };
    for (prop, expected) in [
        (
            Known::ResourceType,
            "<d:resourcetype><d:collection/><card:addressbook/></d:resourcetype>",
        ),
        (
            Known::GetCtag,
            "<cs:getctag>http://sabre.io/ns/sync/7</cs:getctag>",
        ),
        (
            Known::DisplayName,
            "<d:displayname>Work &lt;1&gt;</d:displayname>",
        ),
    ] {
        assert_eq!(render(&row, prop).unwrap(), expected);
    }
    for (prop, part) in [
        (Known::SupportedAddressData, "version=\"4.0\""),
        (Known::SupportedReportSet, "card:addressbook-query"),
    ] {
        assert!(render(&row, prop).unwrap().contains(part), "{part}");
    }
    assert!(
        render(&row, Known::AddressbookDescription).is_none(),
        "an empty description is not reported"
    );
    let mut href = String::new();
    row.write_href(&mut href);
    assert_eq!(href, "/b/work%20%26%20play/");
}

#[test]
fn contacts_carry_line_breaks_through_xml_and_hide_data_when_not_loaded() {
    let head = Head {
        uri: "a.vcf".into(),
        etag: "e".into(),
        size: 3,
        modified_at: 0,
    };
    let row = ObjectRow::from_head(&head, "/c/");
    assert!(render(&row, Known::AddressData).is_none());
    assert_eq!(
        render(&row, Known::ContentType).unwrap(),
        "<d:getcontenttype>text/vcard; charset=utf-8</d:getcontenttype>"
    );
    let object = Object {
        id: 1,
        collection_id: 1,
        uri: "a.vcf".into(),
        uid: "u".into(),
        etag: "e".into(),
        data: "A\r\nB & C".into(),
        size: 3,
        created_at: 0,
        modified_at: 0,
    };
    let full = ObjectRow::from_object(&object, "/c/");
    assert_eq!(
        render(&full, Known::AddressData).unwrap(),
        "<card:address-data>A&#13;\nB &amp; C</card:address-data>"
    );
}

#[test]
fn sync_tokens_round_trip() {
    assert_eq!(parse_sync_token(&sync_token(12)), Some(12));
    assert_eq!(parse_sync_token(""), Some(0));
    assert_eq!(parse_sync_token("http://other/1"), None);
    assert_eq!(parse_sync_token("http://sabre.io/ns/sync/x"), None);
}
