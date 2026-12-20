use std::path::PathBuf;
use std::time::Duration;

use acloud_api::{PluginEditorView, PluginSlotMode, ResourceAccess};
use acloud_core::Cloud;
use acloud_core::access::{AccessDecision, TargetKind, decide};
use acloud_core::files::Entry;
use acloud_plugins::PluginManager;
use axum::Extension;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, header};
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use tokio::sync::mpsc;
use url::Url;

use crate::config::CloudConfig;
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::identity::login::DEVICE_KEY;
use crate::support::Account;
use crate::support::design_live::{self as rooms, CAPABILITY, FRAME_LIMIT, Room, Shared};

const HELLO_DEADLINE: Duration = Duration::from_secs(8);
const CHECK_EVERY: Duration = Duration::from_secs(2);
const IO_DEADLINE: Duration = Duration::from_secs(4);
const QUEUE: usize = 6;

pub fn worker_path() -> Option<PathBuf> {
    let path = laravel::config()
        .section::<CloudConfig>()
        .design_live_worker
        .clone()?;
    if !path.is_absolute() {
        return None;
    }
    let metadata = path.metadata().ok()?;
    if !metadata.is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return None;
        }
    }
    Some(path)
}

#[middleware]
pub async fn ensure_design_live_enabled(request: Request, next: Next) -> laravel::Result<Response> {
    laravel::abort_unless(worker_path().is_some(), 404)?;
    laravel::abort_unless(
        allowed_origin(request.headers(), &laravel::config().app.url),
        403,
    )?;
    Ok(next.run(request).await)
}

pub fn supports(editor: &PluginEditorView) -> bool {
    editor.plugin_id == "design"
        && editor.id == "design"
        && matches!(editor.mode, PluginSlotMode::Engine)
        && matches!(editor.access, ResourceAccess::Available)
        && editor.capabilities.iter().any(|value| value == CAPABILITY)
        && editor
            .extensions
            .iter()
            .any(|ext| ext.trim_start_matches('.').eq_ignore_ascii_case("figcraft"))
}

fn allowed_origin(headers: &HeaderMap, instance: &str) -> bool {
    let mut origins = headers.get_all(header::ORIGIN).iter();
    let Some(supplied) = origins.next().and_then(|entry| entry.to_str().ok()) else {
        return false;
    };
    if origins.next().is_some() {
        return false;
    }
    let Ok(expected) = Url::parse(instance) else {
        return false;
    };
    matches!(expected.scheme(), "http" | "https")
        && supplied == expected.origin().ascii_serialization()
}

struct LiveSession {
    cloud: Cloud,
    manager: PluginManager,
    zone: ResolvedZone,
    worker: PathBuf,
    file: i64,
    user: i64,
    name: String,
    login_token: String,
}

struct Client {
    room: Shared,
    peer: u32,
    can_edit: bool,
    outgoing: mpsc::Receiver<bytes::Bytes>,
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Params(file): Params<i64>,
    cloud: Inject<Cloud>,
    manager: Inject<PluginManager>,
    Extension(zone): Extension<ResolvedZone>,
    headers: HeaderMap,
    login: Session,
    upgrade: WebSocketUpgrade,
) -> Result<Response> {
    let missing = || Failure::from(laravel::abort(404));
    let worker = worker_path().ok_or_else(missing)?;
    if !allowed_origin(&headers, &laravel::config().app.url) {
        return Err(laravel::abort(403).into());
    }
    if !manager
        .active_editors(&zone.snapshot, &zone.trust)
        .iter()
        .any(supports)
    {
        return Err(missing());
    }
    let user = account.user.id;
    let login_token = login
        .get::<String>(DEVICE_KEY)
        .ok_or_else(|| laravel::abort(401))?;
    rooms::current_access(&cloud, user, file)
        .await
        .map_err(|_| missing())?;
    let session = LiveSession {
        cloud: (*cloud).clone(),
        manager: (*manager).clone(),
        zone,
        worker,
        file,
        user,
        name: account.user.display_name.clone(),
        login_token,
    };
    Ok(Response::from_http(
        upgrade
            .max_frame_size(FRAME_LIMIT)
            .max_message_size(FRAME_LIMIT)
            .on_upgrade(move |socket| handle(socket, session)),
    ))
}

async fn admit(session: &LiveSession, hello: &[u8]) -> Option<Client> {
    tokio::time::timeout(CHECK_EVERY, current_session(session))
        .await
        .ok()??;
    let room = rooms::acquire(session.file).await?;
    let (sender, outgoing) = mpsc::channel(QUEUE);
    let (peer, can_edit) = {
        let mut locked = room.lock().await;
        let (entry, can_edit) = rooms::current_access(&session.cloud, session.user, session.file)
            .await
            .ok()?;
        if locked.is_none() {
            *locked = Some(
                Room::open(&session.cloud, &session.worker, session.user, &entry)
                    .await
                    .ok()?,
            );
        }
        let current = locked.as_mut()?;
        if !current.current(&entry) {
            current.fence();
            return None;
        }
        match current.join(&session.name, can_edit, hello, sender).await {
            Ok(Some(peer)) => (peer, can_edit),
            Ok(None) => return None,
            Err(error) => {
                current.fence();
                tracing::warn!(file_id = session.file, error = %error, "Design authority failed while joining");
                return None;
            }
        }
    };
    Some(Client {
        room,
        peer,
        can_edit,
        outgoing,
    })
}

async fn capability(session: &LiveSession) -> Option<()> {
    let snapshot = session.cloud.access.snapshot().await.ok()?;
    if snapshot.zones != session.zone.snapshot.zones
        || !matches!(
            decide(&snapshot, &session.zone.trust, TargetKind::App, "files"),
            AccessDecision::Allowed
        )
        || !session
            .manager
            .active_editors(&snapshot, &session.zone.trust)
            .iter()
            .any(supports)
    {
        return None;
    }
    Some(())
}

async fn current_session(session: &LiveSession) -> Option<()> {
    capability(session).await?;
    session
        .cloud
        .identity
        .sessions
        .touch(session.user, &session.login_token)
        .await
        .ok()??;
    Some(())
}

async fn access(session: &LiveSession, client: &Client) -> Option<Entry> {
    let checked = async {
        current_session(session).await?;
        let (entry, can_edit) = rooms::current_access(&session.cloud, session.user, session.file)
            .await
            .ok()?;
        (can_edit == client.can_edit).then_some(entry)
    };
    tokio::time::timeout(CHECK_EVERY, checked).await.ok()?
}

async fn receive(session: &LiveSession, client: &Client, data: &[u8]) -> bool {
    let mut locked = client.room.lock().await;
    let Some(entry) = access(session, client).await else {
        return false;
    };
    let Some(room) = locked.as_mut() else {
        return false;
    };
    if !room.current(&entry) {
        room.fence();
        return false;
    }
    match room
        .receive(&session.cloud, client.peer, session.user, data)
        .await
    {
        Ok(connected) => connected,
        Err(error) => {
            room.fence();
            tracing::warn!(file_id = session.file, error = %error, "Design authority fenced after a failed edit");
            false
        }
    }
}

async fn handle(mut socket: WebSocket, session: LiveSession) {
    let Ok(Some(Ok(Message::Binary(hello)))) =
        tokio::time::timeout(HELLO_DEADLINE, socket.recv()).await
    else {
        return;
    };
    let Some(client) = admit(&session, &hello).await else {
        return;
    };
    let mut client = client;
    exchange(&mut socket, &session, &mut client).await;
    if let Some(room) = client.room.lock().await.as_mut()
        && room.leave(client.peer).await.is_err()
    {
        room.fence();
    }
}

async fn may_deliver(session: &LiveSession, client: &Client) -> bool {
    let locked = client.room.lock().await;
    let Some(entry) = access(session, client).await else {
        return false;
    };
    locked.as_ref().is_some_and(|room| room.current(&entry))
}

async fn exchange(socket: &mut WebSocket, session: &LiveSession, client: &mut Client) {
    let mut tick = tokio::time::interval(CHECK_EVERY);
    loop {
        tokio::select! {
            _ = tick.tick() => {
                if access(session, client).await.is_none() { break; }
            }
            packet = client.outgoing.recv() => {
                let Some(data) = packet else { break };
                if !may_deliver(session, client).await { break; }
                if !matches!(tokio::time::timeout(IO_DEADLINE, socket.send(Message::Binary(data))).await, Ok(Ok(()))) { break; }
            }
            message = socket.recv() => match message {
                Some(Ok(Message::Binary(data))) => if !receive(session, client, &data).await { break; },
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                _ => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn design_upgrade_requires_only_the_configured_origin() {
        let mut headers = HeaderMap::new();
        assert!(!allowed_origin(&headers, "https://cloud.example"));
        headers.insert(header::ORIGIN, HeaderValue::from_static("null"));
        assert!(!allowed_origin(&headers, "https://cloud.example"));
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://cloud.example:443"),
        );
        assert!(!allowed_origin(&headers, "https://cloud.example"));
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://cloud.example"),
        );
        assert!(allowed_origin(&headers, "https://cloud.example"));
        headers.append(
            header::ORIGIN,
            HeaderValue::from_static("https://other.example"),
        );
        assert!(!allowed_origin(&headers, "https://cloud.example"));
    }
}
