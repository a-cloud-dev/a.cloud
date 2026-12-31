use std::collections::HashMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

use acloud_plugins::{build_acpkg, sign_bytes};
use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Redirect, Response};
use ed25519_dalek::SigningKey;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::{self, Fixture};
use crate::component_http::registry_index::registry_index;
use crate::component_http::store_door::Door;
use crate::component_http::world::World;

pub const REGISTRY: &str = "fixtures";
pub const ICON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="#345"/></svg>"##;

type Files = Arc<RwLock<HashMap<String, Vec<u8>>>>;

#[derive(Clone)]
struct Served {
    door: Door,
    files: Files,
    held: tokio::sync::watch::Sender<bool>,
    downloads: Arc<AtomicUsize>,
}

pub struct Release {
    pub id: &'static str,
    pub version: &'static str,
    pub fixture: Fixture,
    pub needs_cloud: &'static str,
    pub scopes: &'static str,
    pub sections: &'static str,
    pub assets: Vec<(&'static str, Vec<u8>)>,
}

pub fn release(id: &'static str, version: &'static str, fixture: Fixture) -> Release {
    Release {
        id,
        version,
        fixture,
        needs_cloud: "0.7.0",
        scopes: r#""acloud:platform/config""#,
        sections: "",
        assets: vec![("assets/icon.svg", ICON.to_vec())],
    }
}

pub fn picture(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(width, height)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("png");
    bytes.into_inner()
}

impl Release {
    pub fn package(&self) -> Vec<u8> {
        let Self {
            id,
            version,
            needs_cloud,
            scopes,
            ..
        } = self;
        let mut manifest = format!(
            "id = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\nruntime = \"component\"\n\
             entry = \"component.wasm\"\ncategory = \"tools\"\nmin_acloud = \"{needs_cloud}\"\nauthor = \"Unknown Maker\"\n"
        );
        for (path, _) in &self.assets {
            if path.ends_with("icon.svg") {
                manifest.push_str(&format!("icon = \"{path}\"\n"));
            }
        }
        manifest.push_str(&format!(
            "[names]\nen = \"App {id}\"\nde = \"Programm {id}\"\n"
        ));
        manifest.push_str(&format!("[capabilities]\nscopes = [{scopes}]\n"));
        manifest.push_str(self.sections);
        if !self.sections.contains("[[provides]]") {
            manifest.push_str(self.fixture.provides());
        }
        for (path, _) in &self.assets {
            if path.ends_with(".png") {
                manifest.push_str(&format!(
                    "[[screenshots]]\nfile = \"{path}\"\n[screenshots.alt]\nen = \"A screen\"\n"
                ));
            }
        }
        let component = fixtures::build(self.fixture).expect("build the guest component");
        let mut files: Vec<(&str, &[u8])> = vec![("component.wasm", &component)];
        files.extend(
            self.assets
                .iter()
                .map(|(path, bytes)| (*path, bytes.as_slice())),
        );
        build_acpkg(&manifest, &files).expect("build package")
    }
}

pub struct Shelf {
    pub url: String,
    pub files: Files,
    pub door: Door,
    signer: SigningKey,
    held: tokio::sync::watch::Sender<bool>,
    downloads: Arc<AtomicUsize>,
    serving: tokio::task::JoinHandle<()>,
}

impl Drop for Shelf {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

const MOVED_TO: &[u8] = b"moved-to:";

async fn serve(State(served): State<Served>, uri: Uri, headers: HeaderMap) -> Response {
    if !served.door.lets_in(uri.path(), &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if uri.path().ends_with(".acpkg") {
        served.downloads.fetch_add(1, Ordering::SeqCst);
        let _ = served.held.subscribe().wait_for(|held| !held).await;
    }
    match served.files.read().expect("files").get(uri.path()) {
        Some(bytes) => match bytes.strip_prefix(MOVED_TO) {
            Some(target) => Redirect::temporary(&String::from_utf8_lossy(target)).into_response(),
            None => bytes.clone().into_response(),
        },
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

impl Shelf {
    pub async fn open() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind registry");
        let url = format!("http://{}", listener.local_addr().expect("address"));
        let files = Files::default();
        let held = tokio::sync::watch::Sender::new(false);
        let downloads = Arc::new(AtomicUsize::new(0));
        let door = Door::default();
        let served = Served {
            door: door.clone(),
            files: files.clone(),
            held: held.clone(),
            downloads: downloads.clone(),
        };
        let router = Router::new().fallback(serve).with_state(served);
        let serving = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        Self {
            url,
            files,
            door,
            signer: SigningKey::from_bytes(&[42; 32]),
            held,
            downloads,
            serving,
        }
    }

    pub fn hold_packages(&self, held: bool) {
        self.held.send_replace(held);
    }

    pub fn downloads(&self) -> usize {
        self.downloads.load(Ordering::SeqCst)
    }

    pub fn key(&self) -> String {
        hex::encode(self.signer.verifying_key().to_bytes())
    }

    pub fn put(&self, path: &str, bytes: Vec<u8>) {
        self.files
            .write()
            .expect("files")
            .insert(path.to_owned(), bytes);
    }

    pub fn publish(&self, releases: &[Release]) {
        let mut packages = Vec::new();
        for release in releases {
            let name = format!("{}-{}.acpkg", release.id, release.version);
            packages.push((name, release.package()));
            for (asset, content) in &release.assets {
                let path = format!("/{}/{}/{asset}", release.id, release.version);
                self.put(&path, content.clone());
            }
        }
        self.publish_packages(&packages);
    }

    pub fn relist(&self, id: &str, changes: &[(&str, Value)]) {
        let written = self.files.read().expect("files")["/index.json"].clone();
        let mut index: Value = serde_json::from_slice(&written).expect("an index");
        let entry = index["packages"]
            .as_array_mut()
            .and_then(|all| all.iter_mut().find(|entry| entry["id"] == id))
            .expect("the package is listed");
        for (field, value) in changes {
            entry[*field] = value.clone();
        }
        self.sign(index.to_string());
    }

    pub fn redirect(&self, path: &str, target: &str) {
        self.put(path, [MOVED_TO, target.as_bytes()].concat());
    }

    pub fn publish_packages(&self, built: &[(String, Vec<u8>)]) {
        self.publish_packages_at(&self.url, built);
    }

    pub fn publish_packages_at(&self, base: &str, built: &[(String, Vec<u8>)]) {
        let dir = tempfile::tempdir().expect("package folder");
        let mut packages = Vec::new();
        for (name, bytes) in built {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).expect("write package");
            packages.push(path);
            self.put(&format!("/{name}"), bytes.clone());
        }
        self.sign(registry_index(base, &packages, &self.signer));
    }

    fn sign(&self, index: String) {
        let signature = sign_bytes(index.as_bytes(), &self.signer);
        self.put("/index.json.sig", signature.into_bytes());
        self.put("/index.json", index.into_bytes());
    }
}

impl World {
    pub async fn subscribe(&self, shelf: &Shelf) {
        let (status, body) = self
            .admin_send(
                "POST",
                "/admin/store/registries",
                json!({
                    "name": "Fixtures",
                    "url": format!("{}/index.json", shelf.url),
                    "publicKeyEd25519": shelf.key(),
                }),
            )
            .await;
        assert_eq!(status, 302, "{body}");
        let trust = format!("/admin/store/registries/{REGISTRY}/component-trust");
        let (status, body) = self
            .admin_send("PUT", &trust, json!({ "trusted": true }))
            .await;
        assert_eq!(status, 302, "{body}");
    }

    pub async fn sync(&self) -> Value {
        let path = format!("/admin/store/registries/{REGISTRY}/sync");
        let (status, body) = self.admin_send("POST", &path, json!({})).await;
        assert_eq!(status, 302, "{body}");
        self.page("/admin/store", "admin/Store", "store").await
    }

    pub async fn page(&self, path: &str, component: &str, prop: &str) -> Value {
        let response = self
            .app
            .get(path)
            .acting_as(&self.admin)
            .header("x-acloud-zone", "admin")
            .await;
        response.assert_ok();
        response
            .assert_inertia()
            .component(component)
            .prop(prop)
            .cloned()
            .expect("page props")
    }

    pub async fn offer(&self, id: &str) -> Value {
        let path = format!("/store/apps/{id}?install=true");
        self.page(&path, "store/App", "app").await["offer"].clone()
    }

    pub async fn refuses(&self, id: &str, field: &str) {
        let path = format!("/store/apps/{id}?install=true");
        let response = self
            .app
            .get(&path)
            .acting_as(&self.admin)
            .header("x-acloud-zone", "admin")
            .await;
        response.assert_invalid(&[field]);
    }

    pub async fn take(&self, id: &str, request: Value) -> (u16, String) {
        let path = format!("/store/apps/{id}/install");
        self.admin_send("POST", &path, request).await
    }

    pub async fn take_offer(&self, id: &str) {
        let offer = self.offer(id).await;
        assert_eq!(offer["blocked"], Value::Null, "{offer}");
        let (status, body) = self.take(id, confirming(&offer)).await;
        assert_eq!(status, 302, "{body}");
    }

    pub async fn traces(&self) -> (Value, usize) {
        let cloud = self.app.resolve::<acloud_core::Cloud>().await;
        let inventory = acloud_apps::releases(&mut cloud.connection().await.expect("inventory"))
            .await
            .expect("inventory");
        let grants =
            acloud_apps::granted(&mut cloud.connection().await.expect("grants"), "default")
                .await
                .expect("grants");
        let approvals =
            acloud_apps::approved(&mut cloud.connection().await.expect("approvals"), "default")
                .await
                .expect("approvals");
        let rows = json!({
            "plugins": acloud_apps::installed(&mut cloud.connection().await.expect("plugins")).await.expect("plugins").len(),
            "artifacts": inventory.len(),
            "grants": grants.len(),
            "approvals": approvals.len(),
            "revision": acloud_apps::standing(&mut cloud.connection().await.expect("revision"), "default").await.expect("revision").revision,
        });
        (rows, count_files(&self.database.blob_directory()))
    }
}

pub fn edges(view: &Value) -> Value {
    view["connections"]
        .as_array()
        .expect("connections")
        .iter()
        .map(|connection| connection["edge"].clone())
        .collect()
}

pub fn wanted(version: &Value) -> Vec<Value> {
    version["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .map(|view| view["permission"].clone())
        .collect()
}

pub fn confirming(offer: &Value) -> Value {
    let each = |list: &str, part: &str| -> Vec<Value> {
        offer[list]
            .as_array()
            .expect("a list")
            .iter()
            .map(|view| view[part].clone())
            .collect()
    };
    json!({
        "registryId": offer["registryId"],
        "sha256": offer["sha256"],
        "expectedRevision": offer["revision"],
        "permissions": each("permissions", "permission"),
        "connections": each("connections", "edge"),
        "choices": [],
        "subscriptions": heard(offer),
        "turnOn": offer["turnsOn"],
    })
}

pub fn heard(offer: &Value) -> Vec<Value> {
    offer["subscriptions"]
        .as_array()
        .expect("subscriptions")
        .iter()
        .filter(|view| view["isAvailable"] == true)
        .map(|view| view["subscription"].clone())
        .collect()
}

fn count_files(folder: &std::path::Path) -> usize {
    std::fs::read_dir(folder).map_or(0, |entries| {
        entries
            .flatten()
            .map(|entry| {
                let path = entry.path();
                if path.is_dir() { count_files(&path) } else { 1 }
            })
            .sum()
    })
}
