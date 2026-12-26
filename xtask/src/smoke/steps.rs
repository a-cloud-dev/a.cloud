use super::http::Reply;
use super::{Context, checksum, expect};
use crate::error::{Error, Result};
use serde_json::{Value, json};

const RANGE_FROM: usize = 1000;
const RANGE_TO: usize = 1999;
const UPLOAD_NAME: &str = "blob.bin";

pub fn status(context: &mut Context) -> Result<()> {
    let reply = context.sync.send("GET", "/status.php", &[], Vec::new())?;
    expect(reply.status == 200, || {
        format!("GET /status.php answered {}", reply.status)
    })?;
    let json = reply.json()?;
    expect(
        json["installed"] == true || json["installed"].is_boolean(),
        || "status.php has no `installed` field".to_owned(),
    )
}

pub fn open_login(context: &mut Context) -> Result<()> {
    let reply = context.browser.load_html("/login")?;
    let is_fresh_install = reply.status == 302
        && reply
            .header("location")
            .is_some_and(|location| location.ends_with("/setup"));
    expect(reply.status == 200 || is_fresh_install, || {
        format!("GET /login answered {}", reply.status)
    })?;
    if is_fresh_install {
        let setup_page = context.browser.load_html("/setup")?;
        return expect(setup_page.status == 200, || {
            format!("GET /setup answered {}", setup_page.status)
        });
    }
    expect(reply.header("set-cookie").is_some(), || {
        "GET /login set no session or XSRF cookie".to_owned()
    })
}

pub fn setup(context: &mut Context) -> Result<()> {
    let page = context.browser.page("/setup")?;
    let needs_setup =
        page.status == 200 && page.json().is_ok_and(|p| p["component"] == "auth/Setup");
    if !needs_setup {
        return expect(context.existing_account, || {
            "the instance is already set up: pass --user and --password of an existing account"
                .to_owned()
        });
    }
    expect(!context.existing_account, || {
        "the instance needs setup, so --user and --password cannot exist yet".to_owned()
    })?;
    expect(context.may_create_admin, || {
        "the instance has no people yet: pass --create-admin to let the smoke test create the first administrator".to_owned()
    })?;
    let body = json!({"username": context.user, "displayName": "Smoke Test", "password": context.password});
    let reply = context.browser.visit("POST", "/setup", &body)?;
    expect(reply.is_success_or_redirect(), || {
        status_error("POST /setup", &reply)
    })
}

pub fn login(context: &mut Context) -> Result<()> {
    let body = json!({"login": context.user, "password": context.password, "remember": false});
    let reply = context.browser.visit("POST", "/login", &body)?;
    expect(reply.is_success_or_redirect(), || {
        status_error("POST /login", &reply)
    })?;
    let account = context.browser.page("/account")?;
    expect(account.status == 200, || {
        status_error("GET /account after login", &account)
    })?;
    let page = account.json()?;
    expect(
        page["props"]["me"]["username"] == context.user.as_str(),
        || "shared prop `me` is not the logged-in user".to_owned(),
    )
}

pub fn create_folder(context: &mut Context) -> Result<()> {
    let root = context.browser.page("/files")?.json()?;
    context.root_id = root["props"]["view"]["folder"]["id"]
        .as_i64()
        .ok_or_else(|| Error::new("GET /files has no props.view.folder.id"))?;
    let body = json!({"parentId": context.root_id, "name": context.folder_name});
    let reply = context.browser.visit("POST", "/files/folders", &body)?;
    expect(reply.is_success_or_redirect(), || {
        status_error("POST /files/folders", &reply)
    })?;
    let listing = context.browser.page("/files")?.json()?;
    context.folder_id = find_entry(&listing["props"]["view"]["entries"], &context.folder_name)?;
    Ok(())
}

pub fn upload(context: &mut Context) -> Result<()> {
    let path = format!(
        "/files?parentId={}&name={UPLOAD_NAME}&onConflict=rename",
        context.folder_id
    );
    let reply = context.browser.upload(&path, context.payload.clone())?;
    expect(reply.status == 200 || reply.status == 201, || {
        status_error("PUT /files", &reply)
    })?;
    let entry = reply.json()?;
    context.file_id = entry["id"]
        .as_i64()
        .ok_or_else(|| Error::new("PUT /files returned no id"))?;
    let size = entry["size"].as_u64().unwrap_or(0);
    expect(size == context.payload.len() as u64, || {
        format!("stored size {size}, uploaded {}", context.payload.len())
    })
}

pub fn range_download(context: &mut Context) -> Result<()> {
    let path = format!("/files/{}/content", context.file_id);
    let range = format!("bytes={RANGE_FROM}-{RANGE_TO}");
    let part = context
        .browser
        .send("GET", &path, &[("Range", range.as_str())], Vec::new())?;
    expect(part.status == 206, || {
        format!("Range request answered {}, expected 206", part.status)
    })?;
    let expected = format!("bytes {RANGE_FROM}-{RANGE_TO}/{}", context.payload.len());
    expect(
        part.header("content-range") == Some(expected.as_str()),
        || {
            format!(
                "Content-Range was {:?}, expected {expected}",
                part.header("content-range")
            )
        },
    )?;
    expect(part.body == context.payload[RANGE_FROM..=RANGE_TO], || {
        "range bytes differ from the upload".to_owned()
    })?;
    let full = context.browser.send("GET", &path, &[], Vec::new())?;
    expect(
        full.status == 200 && checksum(&full.body) == checksum(&context.payload),
        || "full download differs from the upload".to_owned(),
    )?;
    expect(full.header("etag").is_some(), || {
        "full download has no ETag".to_owned()
    })
}

pub fn app_password(context: &mut Context) -> Result<()> {
    let reply = context.browser.fetch(
        "POST",
        "/account/apps",
        Some(&json!({"name": "xtask smoke"})),
    )?;
    expect(reply.status == 200 || reply.status == 201, || {
        status_error("POST /account/apps", &reply)
    })?;
    let secret = reply.json()?["secret"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| Error::new("no `secret` in the created app token"))?;
    context.sync.use_basic_auth(&context.user.clone(), &secret);
    Ok(())
}

pub fn share_link(context: &mut Context) -> Result<()> {
    let body =
        json!({"grantee": {"kind": "link"}, "role": "viewer", "expiresAt": null, "password": null});
    let reply = context.browser.fetch(
        "POST",
        &format!("/files/{}/shares", context.file_id),
        Some(&body),
    )?;
    expect(reply.status == 200 || reply.status == 201, || {
        status_error("POST /files/{id}/shares", &reply)
    })?;
    let url = reply.json()?["grantee"]["url"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| Error::new("link share has no grantee.url"))?;
    context.share_token = url
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_owned();
    context
        .guest
        .load_html(&format!("/s/{}", context.share_token))?;
    let page = context.guest.page(&format!("/s/{}", context.share_token))?;
    expect(page.status == 200, || {
        status_error("GET /s/{token} without a session", &page)
    })?;
    let name = page.json()?["props"]["share"]["entry"]["name"]
        .as_str()
        .map(str::to_owned);
    expect(name.as_deref() == Some(UPLOAD_NAME), || {
        format!("public page shows {name:?}, expected {UPLOAD_NAME}")
    })?;
    let path = format!(
        "/s/{}/files/{}/content",
        context.share_token, context.file_id
    );
    let download = context.guest.send("GET", &path, &[], Vec::new())?;
    expect(
        download.status == 200 && checksum(&download.body) == checksum(&context.payload),
        || status_error("anonymous download", &download),
    )
}

pub fn trash_and_restore(context: &mut Context) -> Result<()> {
    let id = context.file_id;
    let trashed = context.browser.visit(
        "POST",
        "/files/actions",
        &json!({"action": "trash", "ids": [id]}),
    )?;
    expect(trashed.is_success_or_redirect(), || {
        status_error("POST /files/actions", &trashed)
    })?;
    let listing = context.browser.page("/files/trash")?.json()?;
    find_entry(&listing["props"]["entries"], UPLOAD_NAME)
        .map_err(|_| Error::new("trashed file is not in /files/trash"))?;
    let restored = context.browser.visit(
        "POST",
        "/files/actions",
        &json!({"action": "restore", "ids": [id]}),
    )?;
    expect(restored.is_success_or_redirect(), || {
        status_error("POST /files/actions", &restored)
    })?;
    let folder = context
        .browser
        .page(&format!("/files/folders/{}", context.folder_id))?
        .json()?;
    find_entry(&folder["props"]["view"]["entries"], UPLOAD_NAME)
        .map_err(|_| Error::new("restored file is not back in its folder"))?;
    Ok(())
}

pub fn find_entry(entries: &Value, name: &str) -> Result<i64> {
    entries
        .as_array()
        .into_iter()
        .flatten()
        .find(|e| e["name"] == name)
        .and_then(|e| e["id"].as_i64())
        .ok_or_else(|| Error::new(format!("no entry named {name} in the listing")))
}

pub fn status_error(what: &str, reply: &Reply) -> String {
    format!("{what} answered {}: {}", reply.status, reply.text_head())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_entry_returns_the_id_by_name() {
        let entries = json!([{"id": 1, "name": "a"}, {"id": 2, "name": "b"}]);
        assert_eq!(find_entry(&entries, "b").unwrap(), 2);
        assert!(find_entry(&entries, "c").is_err());
        assert!(find_entry(&Value::Null, "a").is_err());
    }
}
