use std::io;
use std::time::Duration;

use acloud_files::blobs::BlobStream;
use futures_util::{StreamExt, TryStreamExt};
use laravel::http::client::reqwest;
use tokio::sync::watch;
use tokio::time::timeout;

type Answer = Result<reqwest::Response, reqwest::Error>;

pub(super) async fn answer(
    send: impl Future<Output = Answer>,
    idle: Duration,
) -> Result<reqwest::Response, String> {
    match timeout(idle, send).await {
        Ok(answered) => answered.map_err(|error| error.to_string()),
        Err(_) => Err("the store stayed silent".to_owned()),
    }
}

pub(super) async fn upload(
    send: impl Future<Output = Answer>,
    mut moved: watch::Receiver<()>,
    idle: Duration,
) -> Result<reqwest::Response, String> {
    tokio::pin!(send);
    loop {
        tokio::select! {
            answered = &mut send => return answered.map_err(|error| error.to_string()),
            progress = timeout(idle, moved.changed()) => match progress {
                Ok(Ok(())) => {}
                Ok(Err(_)) => return answer(send, idle).await,
                Err(_) => return Err("the store stopped taking bytes".to_owned()),
            },
        }
    }
}

pub(super) fn download(response: reqwest::Response, idle: Duration) -> BlobStream {
    let parts = response.bytes_stream().map_err(io::Error::other).boxed();
    Box::pin(futures_util::stream::try_unfold(
        parts,
        move |mut parts| async move {
            let next = timeout(idle, parts.next())
                .await
                .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "the store stayed silent"))?;
            Ok(next.transpose()?.map(|part| (part, parts)))
        },
    ))
}
