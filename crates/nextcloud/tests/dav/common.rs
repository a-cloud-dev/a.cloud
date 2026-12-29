use acloud_core::Cloud;
use acloud_core::users::{NewUser, User};
use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use http_body_util::BodyExt;
use sqlx::PgPool;
use tempfile::TempDir;
use tower::ServiceExt;

pub const PASSWORD: &str = "correct horse battery";

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub bytes: Bytes,
}

impl Reply {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }

    pub fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    }
}

pub struct Harness {
    pub app: Router,
    pub cloud: Cloud,
    pub user: User,
    pub secret: String,
    _dir: std::sync::Arc<TempDir>,
}

pub fn basic(login: &str, secret: &str) -> String {
    format!("Basic {}", STANDARD.encode(format!("{login}:{secret}")))
}

impl Harness {
    pub async fn new(pool: PgPool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let cloud = Cloud::with_pool(pool, dir.path()).unwrap();
        let user = new_user(&cloud, "alice").await;
        let (_, secret) = cloud.tokens.issue(user.id, "test").await.unwrap();
        let app = acloud_nextcloud::dav::router(cloud.clone());
        Self {
            app,
            cloud,
            user,
            secret,
            _dir: std::sync::Arc::new(dir),
        }
    }

    pub async fn send_as(
        &self,
        login: &str,
        secret: &str,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: impl Into<Body>,
    ) -> Reply {
        let auth = basic(login, secret);
        self.send_with(Some(&auth), method, path, headers, body)
            .await
    }

    pub fn replica(&self) -> Harness {
        let cloud = Cloud::with_pool(self.cloud.db.clone(), self._dir.path()).unwrap();
        Harness {
            app: acloud_nextcloud::dav::router(cloud.clone()),
            cloud,
            user: self.user.clone(),
            secret: self.secret.clone(),
            _dir: std::sync::Arc::clone(&self._dir),
        }
    }

    pub async fn second_user(&self, name: &str) -> (User, String) {
        let user = new_user(&self.cloud, name).await;
        let (_, secret) = self.cloud.tokens.issue(user.id, "test").await.unwrap();
        (user, secret)
    }

    pub async fn guess_from(&self, address: &str, secret: &str) -> StatusCode {
        let request = Request::builder()
            .method("GET")
            .uri("/remote.php/dav/files/alice/x")
            .header("host", "cloud.test")
            .header("authorization", basic("alice", secret))
            .extension(acloud_rights::zones::ClientAddress(address.to_owned()))
            .body(Body::empty())
            .unwrap();
        self.app.clone().oneshot(request).await.unwrap().status()
    }

    pub fn auth(&self) -> String {
        basic("alice", &self.secret)
    }

    pub async fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: impl Into<Body>,
    ) -> Reply {
        self.send_with(Some(&self.auth()), method, path, headers, body)
            .await
    }

    pub async fn send_with(
        &self,
        auth: Option<&str>,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: impl Into<Body>,
    ) -> Reply {
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "cloud.test");
        if let Some(auth) = auth {
            builder = builder.header("authorization", auth);
        }
        for (name, value) in headers {
            builder = builder.header(*name, value.as_bytes());
        }
        let response = self
            .app
            .clone()
            .oneshot(builder.body(body.into()).unwrap())
            .await
            .unwrap();
        let (parts, body) = response.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes();
        Reply {
            status: parts.status,
            headers: parts.headers,
            bytes,
        }
    }

    pub async fn open(&self, auth: &str, path: &str) -> axum::response::Response {
        let request = Request::get(path)
            .header("host", "cloud.test")
            .header("authorization", auth);
        let request = request.body(Body::empty()).unwrap();
        self.app.clone().oneshot(request).await.unwrap()
    }

    pub async fn propfind(&self, path: &str, depth: &str, body: &str) -> Reply {
        self.send(
            "PROPFIND",
            path,
            &[("depth", depth), ("content-type", "application/xml")],
            body.to_owned(),
        )
        .await
    }

    pub async fn root_etag(&self) -> String {
        let reply = self
            .propfind(
                "/remote.php/dav/files/alice/",
                "0",
                r#"<d:propfind xmlns:d="DAV:"><d:prop><d:getetag/></d:prop></d:propfind>"#,
            )
            .await;
        assert_eq!(reply.status, StatusCode::MULTI_STATUS, "{}", reply.text());
        between(&reply.text(), "<d:getetag>", "</d:getetag>").to_owned()
    }

    pub async fn get_text(&self, path: &str) -> String {
        self.send("GET", path, &[], "").await.text()
    }

    pub async fn put(&self, path: &str, body: &str) -> Reply {
        self.send("PUT", &files(path), &[], body.to_owned()).await
    }
}

async fn new_user(cloud: &Cloud, name: &str) -> User {
    cloud
        .users
        .create(
            &acloud_core::iam::By::System("test"),
            NewUser {
                username: name.to_owned(),
                display_name: format!("{name} display"),
                email: None,
                password: PASSWORD.to_owned(),
                is_admin: name == "alice",
                quota_bytes: None,
            },
        )
        .await
        .unwrap()
}

pub fn files(path: &str) -> String {
    format!("/remote.php/dav/files/alice/{path}")
}

pub fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text.find(start).map_or(0, |index| index + start.len());
    let rest = &text[from..];
    &rest[..rest.find(end).unwrap_or(rest.len())]
}

pub fn count(text: &str, needle: &str) -> usize {
    text.matches(needle).count()
}
