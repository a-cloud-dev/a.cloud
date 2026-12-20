use crate::job::Request;
use acloud_tex_compiler::wire;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::{
    collections::VecDeque,
    io,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    net::{UnixListener, UnixStream},
    sync::{Mutex, Semaphore},
    time::timeout,
};

const MB: usize = 1024 * 1024;
type Key = [u8; 32];

pub fn key(scope: &str, data: &[&[u8]]) -> Key {
    let mut hash = Sha256::new();
    hash.update(scope.len().to_be_bytes());
    hash.update(scope);
    for input in data {
        hash.update(input.len().to_be_bytes());
        hash.update(input);
    }
    hash.finalize().into()
}

#[derive(Default)]
pub struct Cache {
    entries: VecDeque<(Key, Vec<u8>)>,
    size: usize,
}

impl Cache {
    pub fn get(&self, id: Key) -> Option<&[u8]> {
        self.entries
            .iter()
            .find(|(k, _)| *k == id)
            .map(|(_, v)| v.as_slice())
    }

    pub fn put(&mut self, id: Key, value: Vec<u8>) {
        if value.len() > 24 * MB {
            return;
        }
        self.size += value.len();
        self.entries.push_back((id, value));
        while self.size > 64 * MB || self.entries.len() > 64 {
            if let Some((_, old)) = self.entries.pop_front() {
                self.size -= old.len();
            }
        }
    }
}

fn failure(log: &str) -> Value {
    json!({"ok":false, "log":log, "pdfBase64":null,"durationMs":0,"cached":false})
}

async fn process(cache: &Mutex<Cache>, packet: Value) -> io::Result<Value> {
    let scope = packet["scope"].as_str().unwrap_or_default();
    if scope.is_empty() && packet.get("request") == Some(&Value::Null) {
        return Ok(json!({"ready":true}));
    }
    let Ok(request) = serde_json::from_value::<Request>(packet["request"].clone()) else {
        return Ok(failure("Invalid compiler request"));
    };
    if let Some(path) = request.unsupported_path() {
        return Ok(failure(&format!(
            "Unsupported TeX project path: {}",
            path.chars().take(250).collect::<String>()
        )));
    }
    if scope.is_empty() || scope.len() > 256 || !request.valid() {
        return Ok(failure("Invalid TeX project, size or engine"));
    }
    let Ok(mut cache) = cache.try_lock() else {
        return Ok(failure("The TeX compiler is busy. Please retry shortly."));
    };
    let start = Instant::now();
    let id = key(scope, &[&serde_json::to_vec(&packet["request"])?]);
    let mut response = if let Some(hit) = cache.get(id) {
        let mut value: Value = serde_json::from_slice(hit)?;
        value["cached"] = json!(true);
        value
    } else {
        match timeout(Duration::from_secs(90), request.run(scope, &mut cache)).await {
            Ok(Ok(response)) => {
                if response["ok"] == true {
                    cache.put(id, serde_json::to_vec(&response)?);
                }
                response
            }
            Ok(Err(_)) => failure(
                "TeX worker failed. Check engine installation, resource limits and isolation.",
            ),
            Err(_) => failure("Compilation exceeded 90 seconds."),
        }
    };
    response["durationMs"] = json!(start.elapsed().as_millis());
    Ok(response)
}

async fn respond(mut stream: UnixStream, cache: Arc<Mutex<Cache>>) -> io::Result<()> {
    let message = timeout(Duration::from_secs(5), wire::read(&mut stream)).await??;
    let reply = process(&cache, message).await?;
    timeout(Duration::from_secs(4), wire::write(&mut stream, &reply)).await?
}

pub fn socket() -> io::Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os("TEX_COMPILER_SOCKET")
            .ok_or_else(|| io::Error::other("TEX_COMPILER_SOCKET missing"))?,
    ))
}

pub async fn serve() -> io::Result<()> {
    crate::sandbox::probe().await?;
    let socket = socket()?;
    if socket
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_socket())
    {
        if UnixStream::connect(&socket).await.is_ok() {
            return Err(io::Error::other("TeX worker already running"));
        }
        std::fs::remove_file(&socket)?;
    }
    let server = UnixListener::bind(&socket)?;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))?;
    let cache = Arc::new(Mutex::new(Cache::default()));
    let limit = Arc::new(Semaphore::new(4));
    loop {
        let slot = limit
            .clone()
            .acquire_owned()
            .await
            .map_err(io::Error::other)?;
        let (stream, _) = server.accept().await?;
        let cache = cache.clone();
        tokio::spawn(async move {
            let _slot = slot;
            let _ = respond(stream, cache).await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_separates_projects_and_inputs() {
        assert_ne!(key("a", &[b"x"]), key("b", &[b"x"]));
        assert_ne!(key("a", &[b"x", b"y"]), key("a", &[b"xy"]));
        let mut cache = Cache::default();
        for n in 0..65 {
            cache.put([n; 32], vec![n]);
        }
        assert!(cache.get([0; 32]).is_none());
        assert_eq!(cache.get([64; 32]), Some([64].as_slice()));
    }
}
