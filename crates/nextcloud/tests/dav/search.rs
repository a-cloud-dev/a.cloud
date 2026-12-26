use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
use acloud_core::testing::library::every_fourth_a_picture;
use acloud_files::Permissions;
use axum::http::StatusCode;
use sqlx::PgPool;

use crate::common::{Harness, Reply, between, files};

const IOS_MEDIA: &str = include_str!("clients/ios-media.xml");
const IOS_MISSING: &str = include_str!("clients/ios-missing-capture-date.xml");
const IOS_FAVORITES: &str = include_str!("clients/ios-favorites.xml");
const IOS_DAY: &str = include_str!("clients/ios-day.xml");
const IOS_FILE_ID: &str = include_str!("clients/ios-file-id.xml");
const ANDROID_GALLERY: &str = include_str!("clients/android-gallery.xml");
const ANDROID_RECENT: &str = include_str!("clients/android-recent.xml");
const MODIFIED: &str = "d:getlastmodified";
const CAPTURED: &str = "nc:metadata-photos-original_date_time";

struct Media<'a> {
    href: &'a str,
    date: &'a str,
    less: &'a str,
    greater: &'a str,
    missing: &'a str,
    favorites: &'a str,
    days: String,
}

const ALL: Media<'_> = Media {
    href: "/files/alice",
    date: MODIFIED,
    less: "2023-11-14T23:13:20+01:00",
    greater: "0001-01-01T00:00:00Z",
    missing: "",
    favorites: "",
    days: String::new(),
};

impl Media<'_> {
    fn body(&self) -> String {
        IOS_MEDIA
            .replace("{missing}", self.missing)
            .replace("{favorites}", self.favorites)
            .replace("{days}", &self.days)
            .replace("{href}", self.href)
            .replace("{date}", self.date)
            .replace("{less}", self.less)
            .replace("{greater}", self.greater)
            .replace("{limit}", "1000")
    }
}

fn gallery(start: &str, end: &str, limit: &str) -> String {
    ANDROID_GALLERY
        .replace("{user}", "alice")
        .replace("{start}", start)
        .replace("{end}", end)
        .replace("{limit}", limit)
}

async fn search(harness: &Harness, body: String) -> Reply {
    let headers = [("content-type", "text/xml")];
    harness
        .send("SEARCH", "/remote.php/dav/", &headers, body)
        .await
}

async fn found(harness: &Harness, body: String) -> Vec<String> {
    let reply = search(harness, body).await;
    assert_eq!(reply.status, StatusCode::MULTI_STATUS, "{}", reply.text());
    let text = reply.text();
    let hrefs = text.split("<d:response>").skip(1);
    hrefs
        .map(|one| between(one, "/files/alice/", "</d:href>").to_owned())
        .collect()
}

async fn store(harness: &Harness, path: &str, mtime: i64) {
    let mtime = mtime.to_string();
    let headers = [("x-oc-mtime", mtime.as_str())];
    let stored = harness.send("PUT", &files(path), &headers, "x").await;
    assert_eq!(stored.status, StatusCode::CREATED, "{path}");
}

async fn library(pool: PgPool) -> Harness {
    let harness = Harness::new(pool).await;
    harness.send("MKCOL", &files("trip%201"), &[], "").await;
    store(&harness, "new.png", 1_700_000_000).await;
    store(&harness, "trip%201/film.mp4", 1_600_000_000).await;
    store(&harness, "trip%201/image.txt", 1_650_000_000).await;
    store(&harness, "old.jpg", 1_500_000_000).await;
    let (bob, secret) = harness.second_user("bob").await;
    let theirs = "/remote.php/dav/files/bob";
    let headers = [("x-oc-mtime", "1550000000")];
    for (method, path) in [
        ("MKCOL", "album"),
        ("PUT", "album/bob.png"),
        ("PUT", "hidden.png"),
    ] {
        let path = format!("{theirs}/{path}");
        let made = harness
            .send_as("bob", &secret, method, &path, &headers, "")
            .await;
        assert_eq!(made.status, StatusCode::CREATED, "{path}");
    }
    let album = ["album".to_owned()];
    let album = harness.cloud.files().resolve(bob.id, &album).await.unwrap();
    let terms = ShareTerms {
        permissions: Permissions::READ,
        expires_at: None,
        password: PasswordChange::Keep,
    };
    let to = NewGrantee::User(harness.user.id);
    let shares = &harness.cloud.shares;
    shares
        .create(bob.id, album.node.id, to, terms)
        .await
        .unwrap();
    harness
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_gallery_of_android_finds_pictures_and_films_newest_first(pool: PgPool) {
    let harness = library(pool).await;

    let all = found(&harness, gallery("0", "1700000001", "150")).await;
    assert_eq!(
        all,
        ["new.png", "trip%201/film.mp4", "album/bob.png", "old.jpg"]
    );
    let first = found(&harness, gallery("0", "1700000001", "2")).await;
    assert_eq!(first, ["new.png", "trip%201/film.mp4"]);
    let older = found(&harness, gallery("0", "1600000000", "150")).await;
    assert_eq!(older, ["album/bob.png", "old.jpg"]);
    let none = found(&harness, gallery("0", "1000", "150")).await;
    assert!(none.is_empty());
    let recent = ANDROID_RECENT
        .replace("{user}", "alice")
        .replace("{after}", "2022-01-01T00:00:00Z");
    let recent = found(&harness, recent).await;
    assert_eq!(recent, ["new.png", "trip%201/image.txt"]);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn the_photos_of_ios_are_found_by_date_folder_favorite_and_day(pool: PgPool) {
    let harness = library(pool).await;
    let star = r#"<d:propertyupdate xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:set><d:prop><oc:favorite>1</oc:favorite></d:prop></d:set></d:propertyupdate>"#;
    harness
        .send("PROPPATCH", &files("old.jpg"), &[], star)
        .await;

    let all = ["new.png", "trip%201/film.mp4", "album/bob.png", "old.jpg"];
    assert_eq!(found(&harness, ALL.body()).await, all);
    let uncaptured = Media {
        missing: IOS_MISSING,
        ..ALL
    };
    assert_eq!(found(&harness, uncaptured.body()).await, all);
    let captured = Media {
        date: CAPTURED,
        less: "1700000000",
        greater: "1",
        ..ALL
    };
    assert!(found(&harness, captured.body()).await.is_empty());
    let folder = Media {
        href: "/files/alice/trip 1",
        ..ALL
    };
    let folder = found(&harness, folder.body()).await;
    assert_eq!(folder, ["trip%201/film.mp4"]);
    let favorites = Media {
        favorites: IOS_FAVORITES,
        ..ALL
    };
    assert_eq!(found(&harness, favorites.body()).await, ["old.jpg"]);
    let day = |start, end| IOS_DAY.replace("{start}", start).replace("{end}", end);
    let days = [
        day("2019-02-12T00:00:00+01:00", "2019-02-13T00:00:00+01:00"),
        day("2020-09-13T00:00:00+02:00", "2020-09-14T00:00:00+02:00"),
    ];
    let days = Media {
        days: format!("<d:or>{}</d:or>", days.concat()),
        ..ALL
    };
    assert_eq!(
        found(&harness, days.body()).await,
        ["trip%201/film.mp4", "album/bob.png"]
    );
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_search_stays_below_a_folder_of_the_person_who_asks(pool: PgPool) {
    let harness = library(pool).await;
    for href in ["/files/bob", "/files/alice/nowhere", "/trashbin/alice"] {
        let reply = search(&harness, Media { href, ..ALL }.body()).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{href}");
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn ios_finds_a_file_by_its_number(pool: PgPool) {
    let harness = library(pool).await;
    let ann = harness.user.id;
    let path = ["trip 1".to_owned(), "film.mp4".to_owned()];
    let film = harness.cloud.files().resolve(ann, &path).await.unwrap();
    let bob = harness.cloud.users.find_by_username("bob").await.unwrap();
    let hidden = ["hidden.png".to_owned()];
    let hidden = harness.cloud.files().resolve(bob.id, &hidden).await;
    let hidden = hidden.unwrap().node.id;
    store(&harness, &format!("{}.png", film.node.id), 1_400_000_000).await;
    let body = |id: i64| {
        IOS_FILE_ID
            .replace("{user}", "alice")
            .replace("{id}", &id.to_string())
    };

    let by_number = found(&harness, body(film.node.id)).await;
    assert_eq!(by_number, ["trip%201/film.mp4"]);
    assert!(found(&harness, body(hidden)).await.is_empty());
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_search_that_is_not_understood_is_refused_and_never_empty(pool: PgPool) {
    let harness = library(pool).await;
    let types = between(ANDROID_GALLERY, "<d:where>", "</d:where>");
    for condition in [
        "<d:eq><d:prop><d:getcontentlength/></d:prop><d:literal>7</d:literal></d:eq>",
        "<d:not><d:is-collection/></d:not>",
        "<d:gt><d:prop><d:getlastmodified/></d:prop><d:literal>yesterday</d:literal></d:gt>",
    ] {
        let reply = search(&harness, ANDROID_GALLERY.replace(types, condition)).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{}", reply.text());
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn an_answer_cut_below_what_was_asked_for_is_refused(pool: PgPool) {
    let harness = library(pool).await;
    let home = harness.cloud.files().root(harness.user.id).await.unwrap();
    every_fourth_a_picture(&harness.cloud.db, home.node.id, 4000, 1_400_000_000)
        .await
        .unwrap();

    let full = found(&harness, gallery("0", "1700000001", "1000")).await;
    assert_eq!(full.len(), 1000);
    let more = search(&harness, gallery("0", "1700000001", "1001")).await;
    assert_eq!(more.status, StatusCode::INSUFFICIENT_STORAGE);
}
