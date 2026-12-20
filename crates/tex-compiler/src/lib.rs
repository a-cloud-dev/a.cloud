use serde_json::Value;
use std::{io, path::Path};

#[cfg(unix)]
pub mod wire {
    use serde_json::Value;
    use std::io;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::UnixStream,
    };

    const LIMIT: usize = 24 * 1024 * 1024;

    pub async fn read(stream: &mut UnixStream) -> io::Result<Value> {
        let size = stream.read_u32().await? as usize;
        if size == 0 || size > LIMIT {
            return Err(io::Error::other("Invalid TeX frame length"));
        }
        let mut bytes = vec![0; size];
        stream.read_exact(&mut bytes).await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    pub async fn write(stream: &mut UnixStream, value: &Value) -> io::Result<()> {
        let bytes = serde_json::to_vec(value)?;
        if bytes.len() > LIMIT {
            return Err(io::Error::other("TeX frame too large"));
        }
        stream.write_u32(bytes.len() as u32).await?;
        stream.write_all(&bytes).await
    }
}

#[cfg(unix)]
pub async fn submit(socket: &Path, scope: String, request: Value) -> io::Result<Value> {
    tokio::time::timeout(std::time::Duration::from_secs(100), async {
        let mut stream = tokio::net::UnixStream::connect(socket).await?;
        wire::write(
            &mut stream,
            &serde_json::json!({"scope": scope, "request": request}),
        )
        .await?;
        wire::read(&mut stream).await
    })
    .await?
}

#[cfg(not(unix))]
pub async fn submit(_: &Path, _: String, _: Value) -> io::Result<Value> {
    Err(io::Error::other("TeX compilation requires Unix sockets"))
}

pub async fn available(socket: &Path) -> bool {
    tokio::time::timeout(
        std::time::Duration::from_secs(2),
        submit(socket, String::new(), Value::Null),
    )
    .await
    .is_ok_and(|reply| reply.is_ok_and(|value| value["ready"] == true))
}
