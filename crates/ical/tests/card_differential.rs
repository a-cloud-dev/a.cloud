#![expect(clippy::unwrap_used)]

use calcard::vcard::{VCard, VCardEntry, VCardProperty, VCardValue};

use acloud_ical::{ContactFields, LabeledValue, Node, card, parse_root};

const FIXTURES: [(&str, &str); 6] = [
    ("apple_v3", include_str!("fixtures/apple_v3.vcf")),
    ("nextcloud_v4", include_str!("fixtures/nextcloud_v4.vcf")),
    ("google_v3", include_str!("fixtures/google_v3.vcf")),
    (
        "thunderbird_v4",
        include_str!("fixtures/thunderbird_v4.vcf"),
    ),
    (
        "apple_group_v3",
        include_str!("fixtures/apple_group_v3.vcf"),
    ),
    ("group_v4", include_str!("fixtures/group_v4.vcf")),
];

const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

fn fixture(name: &str) -> &'static str {
    FIXTURES
        .iter()
        .find(|(found, _)| *found == name)
        .map(|(_, data)| *data)
        .unwrap()
}

fn node(data: &str) -> Node {
    parse_root(data, "VCARD").unwrap()
}

fn texts(entry: &VCardEntry) -> Vec<String> {
    entry
        .values
        .iter()
        .filter_map(|value| match value {
            VCardValue::Text(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn all(card: &VCard, property: &VCardProperty) -> Vec<Vec<String>> {
    card.entries
        .iter()
        .filter(|entry| entry.name == *property)
        .map(texts)
        .collect()
}

fn first(card: &VCard, property: &VCardProperty, index: usize) -> String {
    all(card, property)
        .first()
        .and_then(|values| values.get(index).cloned())
        .unwrap_or_default()
}

fn plain(values: Vec<Vec<String>>) -> Vec<String> {
    values
        .into_iter()
        .map(|values| {
            let text = values.join(",");
            text.strip_prefix("tel:").unwrap_or(&text).to_owned()
        })
        .collect()
}

fn single_values(ours: &ContactFields, theirs: &VCard) -> Vec<(String, String)> {
    vec![
        (ours.full_name.clone(), first(theirs, &VCardProperty::Fn, 0)),
        (
            ours.family_name.clone(),
            first(theirs, &VCardProperty::N, 0),
        ),
        (ours.given_name.clone(), first(theirs, &VCardProperty::N, 1)),
        (
            ours.middle_name.clone(),
            first(theirs, &VCardProperty::N, 2),
        ),
        (ours.prefix.clone(), first(theirs, &VCardProperty::N, 3)),
        (ours.suffix.clone(), first(theirs, &VCardProperty::N, 4)),
        (
            ours.organization.clone(),
            first(theirs, &VCardProperty::Org, 0),
        ),
        (
            ours.nickname.clone(),
            first(theirs, &VCardProperty::Nickname, 0),
        ),
        (
            ours.job_title.clone(),
            first(theirs, &VCardProperty::Title, 0),
        ),
        (ours.notes.clone(), first(theirs, &VCardProperty::Note, 0)),
    ]
}

fn values(entries: &[LabeledValue]) -> Vec<String> {
    entries.iter().map(|entry| entry.value.clone()).collect()
}

fn list_values(ours: &ContactFields, theirs: &VCard) -> Vec<(Vec<String>, Vec<String>)> {
    let mut labels = ours.labels.clone();
    if ours.is_favorite {
        labels.push("starred".to_owned());
    }
    vec![
        (
            values(&ours.emails),
            plain(all(theirs, &VCardProperty::Email)),
        ),
        (
            values(&ours.phones),
            plain(all(theirs, &VCardProperty::Tel)),
        ),
        (values(&ours.urls), plain(all(theirs, &VCardProperty::Url))),
        (
            ours.addresses.iter().map(|a| a.street.clone()).collect(),
            all(theirs, &VCardProperty::Adr)
                .into_iter()
                .map(|parts| parts.get(2).cloned().unwrap_or_default())
                .collect(),
        ),
        (
            labels,
            all(theirs, &VCardProperty::Categories)
                .into_iter()
                .flatten()
                .collect(),
        ),
    ]
}

#[test]
fn parsed_fields_agree_with_calcard() {
    for (name, data) in FIXTURES {
        let ours = card::fields(&node(data));
        let theirs = VCard::parse(data).unwrap();
        for (our, their) in single_values(&ours, &theirs) {
            assert_eq!(our, their, "{name}");
        }
        for (our, their) in list_values(&ours, &theirs) {
            assert_eq!(our, their, "{name}");
        }
    }
}

#[test]
fn groups_labels_and_vcard3_types_are_read_by_both() {
    let apple = card::fields(&node(fixture("apple_v3")));
    let labels: Vec<&str> = apple.emails.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels, ["other", "work"]);
    assert_eq!(apple.phones[1].label, "Labor");
    assert_eq!(apple.dates[0].label, "anniversary");
    assert_eq!(apple.addresses[0].country, "Sverige");
    assert_eq!(apple.birthday.as_deref(), Some("1980-04-01"));
    let theirs = VCard::parse(fixture("apple_v3")).unwrap();
    let grouped: Vec<Option<&str>> = theirs
        .entries
        .iter()
        .filter(|entry| entry.name.as_str().eq_ignore_ascii_case("X-ABLABEL"))
        .map(|entry| entry.group.as_deref())
        .collect();
    assert_eq!(grouped, [Some("item1"), Some("item2"), Some("item4")]);
    let google = card::fields(&node(fixture("google_v3")));
    assert_eq!(google.urls[0].label, "Blog");
    assert_eq!(google.birthday.as_deref(), Some("--0412"));
    let nextcloud = card::fields(&node(fixture("nextcloud_v4")));
    assert_eq!(nextcloud.custom[0].label, "shoe size");
    assert_eq!(nextcloud.dates[0].value, "2010-06-12");
}

fn calcard_photo(data: &str) -> Option<(Option<String>, Vec<u8>)> {
    let parsed = VCard::parse(data).ok()?;
    let entry = parsed.property(&VCardProperty::Photo)?;
    entry.values.iter().find_map(|value| match value {
        VCardValue::Binary(binary) => Some((binary.content_type.clone(), binary.data.clone())),
        _ => None,
    })
}

fn photo_card(line: &str) -> String {
    format!("BEGIN:VCARD\r\nVERSION:3.0\r\nFN:x\r\nUID:x\r\n{line}\r\nEND:VCARD\r\n")
}

#[test]
fn photos_decode_the_same_in_every_form() {
    let pixel = calcard_photo(&photo_card(&format!("PHOTO;ENCODING=b:{PIXEL}")))
        .unwrap()
        .1;
    assert_eq!(&pixel[1..4], b"PNG");
    let cases = [
        (fixture("apple_v3").to_owned(), "image/png"),
        (fixture("nextcloud_v4").to_owned(), "image/png"),
        (
            photo_card(&format!("PHOTO;ENCODING=b;TYPE=JPEG:{PIXEL}")),
            "image/jpeg",
        ),
        (
            photo_card(&format!("PHOTO;ENCODING=b:{PIXEL}")),
            "image/jpeg",
        ),
        (
            photo_card(&format!("PHOTO;ENCODING=BASE64;TYPE=image/png:{PIXEL}")),
            "image/png",
        ),
        (
            photo_card(&format!("PHOTO;VALUE=uri:data:image/gif;base64,{PIXEL}")),
            "image/gif",
        ),
        (
            photo_card(&format!("item7.PHOTO;ENCODING=b;TYPE=PNG:{PIXEL}")),
            "image/png",
        ),
    ];
    for (data, media) in &cases {
        let (found_media, bytes) = card::photo(&node(data)).unwrap();
        assert_eq!(bytes, pixel, "{data}");
        assert_eq!(found_media, *media, "{data}");
        assert_eq!(
            calcard_photo(data)
                .unwrap()
                .0
                .unwrap_or("image/jpeg".to_owned()),
            *media
        );
        assert!(card::has_photo(&node(data)));
    }
    let linked = photo_card("PHOTO;VALUE=uri:https://example.org/me.jpg");
    assert_eq!(card::photo(&node(&linked)), None);
    assert!(!card::has_photo(&node(&linked)));
    let broken = photo_card("PHOTO;ENCODING=b;TYPE=PNG:@@not base64@@");
    assert_eq!(card::photo(&node(&broken)), None);
    assert_eq!(card::photo(&node(fixture("google_v3"))), None);
}

#[test]
fn ours_round_trips_every_card_byte_for_byte() {
    for (name, data) in FIXTURES {
        assert_eq!(node(data).render(), data, "{name}");
    }
}

fn written(name: &str) -> Node {
    node(&VCard::parse(fixture(name)).unwrap().to_string())
}

#[test]
fn calcard_round_trips_keep_unknown_properties_but_change_values() {
    for (name, data) in FIXTURES {
        let before: Vec<String> = node(data).props().map(|p| p.name.clone()).collect();
        let after: Vec<String> = written(name).props().map(|p| p.name.clone()).collect();
        let upper = |names: Vec<String>| -> Vec<String> {
            names.into_iter().map(|n| n.to_ascii_uppercase()).collect()
        };
        assert_eq!(upper(before), upper(after), "{name}");
    }
    let photo = written("nextcloud_v4").get("PHOTO").unwrap().value.clone();
    assert!(photo.starts_with("data:image/png;base64\\,"));
    let android = written("google_v3")
        .get("X-ANDROID-CUSTOM")
        .unwrap()
        .value
        .clone();
    assert!(android.contains("nickname\\;Pri"));
    assert_eq!(written("google_v3").get("BDAY").unwrap().value, "--04-12");
    let apple = written("apple_v3");
    assert_eq!(apple.get("FN").unwrap().param("CHARSET"), Some("UTF-8"));
    assert_eq!(written("group_v4").get("KIND").unwrap().value, "GROUP");
}
