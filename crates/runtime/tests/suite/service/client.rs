use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

use super::house::PATIENCE;

pub struct Client<S>(BufReader<S>);

impl<S: AsyncRead + AsyncWrite + Unpin> Client<S> {
    pub fn new(stream: S) -> Self {
        Self(BufReader::new(stream))
    }

    pub async fn say(&mut self, text: &str) {
        self.send(format!("{text}\n").as_bytes()).await;
    }

    pub async fn tell(&mut self, text: &str) {
        self.send(format!("{text}\r\n").as_bytes()).await;
    }

    pub async fn send(&mut self, bytes: &[u8]) {
        self.0.write_all(bytes).await.unwrap();
        self.0.flush().await.unwrap();
    }

    pub async fn hear(&mut self) -> String {
        let mut line = String::new();
        let heard = tokio::time::timeout(PATIENCE, self.0.read_line(&mut line)).await;
        heard.expect("nothing was said").unwrap();
        line.trim_end().to_owned()
    }

    pub async fn ask(&mut self, text: &str) -> String {
        self.say(text).await;
        self.hear().await
    }

    pub async fn take(&mut self, count: usize) -> Vec<u8> {
        let mut bytes = vec![0; count];
        let taken = tokio::time::timeout(PATIENCE, self.0.read_exact(&mut bytes)).await;
        taken.expect("too few bytes came").unwrap();
        bytes
    }

    pub async fn still_answers(&mut self, text: &str) -> bool {
        let line = format!("{text}\n");
        let mut answer = String::new();
        self.0.write_all(line.as_bytes()).await.is_ok()
            && self
                .0
                .read_line(&mut answer)
                .await
                .is_ok_and(|length| length > 0)
    }

    pub async fn is_closed_within(&mut self, time: Duration) -> bool {
        let mut rest = Vec::new();
        tokio::time::timeout(time, self.0.read_to_end(&mut rest))
            .await
            .is_ok()
    }

    pub async fn rest(&mut self) -> Vec<u8> {
        let mut rest = Vec::new();
        let read = tokio::time::timeout(PATIENCE, self.0.read_to_end(&mut rest));
        let _ended = read.await.expect("the connection stays open");
        rest
    }

    pub fn into_inner(self) -> S {
        self.0.into_inner()
    }
}
