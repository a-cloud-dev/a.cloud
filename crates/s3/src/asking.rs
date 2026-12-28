use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use acloud_files::blobs::BlobStream;
use aws_runtime::auth::PayloadSigningOverride;
use aws_sdk_s3::config::interceptors::{
    BeforeDeserializationInterceptorContextMut, BeforeSerializationInterceptorContextRef,
    BeforeTransmitInterceptorContextMut,
};
use aws_sdk_s3::config::{ConfigBag, Intercept, RuntimeComponents};
use aws_sdk_s3::error::{BoxError, DisplayErrorContext, ProvideErrorMetadata, SdkError};
use aws_sdk_s3::primitives::{ByteStream, SdkBody};
use bytes::Bytes;
use http_body::{Body, Frame, SizeHint};
use http_body_util::Limited;
use tokio::sync::watch;
use tokio::time::timeout;

const MAX_ANSWER_BYTES: usize = 1024 * 1024;

pub(crate) type Answer<T> = Result<T, Refusal>;
pub(crate) type Sent<T, E> = Result<T, SdkError<E>>;

#[derive(Debug)]
pub(crate) struct Refusal {
    pub status: Option<u16>,
    pub code: Option<String>,
    pub reason: String,
}

impl Refusal {
    pub(crate) fn is_missing_object(&self) -> bool {
        matches!(self.code.as_deref(), Some("NoSuchKey" | "NoSuchUpload"))
    }
}

impl<E> From<SdkError<E>> for Refusal
where
    E: ProvideErrorMetadata + std::error::Error + 'static,
{
    fn from(error: SdkError<E>) -> Self {
        Self {
            status: error.raw_response().map(|answer| answer.status().as_u16()),
            code: error.code().map(str::to_owned),
            reason: DisplayErrorContext(&error).to_string(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Progress {
    moved: watch::Sender<()>,
    sent: Arc<AtomicU64>,
    payload: Option<String>,
}

impl Progress {
    pub(crate) fn signing(self, payload: String) -> Self {
        Self {
            payload: Some(payload),
            ..self
        }
    }
}

pub(crate) async fn ask<T, E, F>(
    send: impl FnOnce(Progress) -> F,
    sent: &Arc<AtomicU64>,
    idle: Duration,
) -> Answer<T>
where
    F: Future<Output = Sent<T, E>>,
    E: ProvideErrorMetadata + std::error::Error + 'static,
{
    let (moved, mut moving) = watch::channel(());
    let progress = Progress {
        moved: moved.clone(),
        sent: Arc::clone(sent),
        payload: None,
    };
    let answer = send(progress);
    tokio::pin!(answer);
    loop {
        tokio::select! {
            answered = &mut answer => return answered.map_err(Refusal::from),
            still = timeout(idle, moving.changed()) => if still.is_err() {
                return Err(Refusal {
                    status: None,
                    code: None,
                    reason: "the store stayed silent".to_owned(),
                });
            },
        }
    }
}

pub(crate) fn download(body: ByteStream, idle: Duration) -> BlobStream {
    Box::pin(futures_util::stream::try_unfold(
        body,
        move |mut body| async move {
            let next = timeout(idle, body.next())
                .await
                .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "the store stayed silent"))?;
            let next = next.transpose().map_err(io::Error::other)?;
            Ok(next.map(|part| (part, body)))
        },
    ))
}

impl Intercept for Progress {
    fn name(&self) -> &'static str {
        "Progress"
    }

    fn read_before_execution(
        &self,
        _: &BeforeSerializationInterceptorContextRef<'_>,
        settings: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        if let Some(payload) = &self.payload {
            settings
                .interceptor_state()
                .store_put(PayloadSigningOverride::Precomputed(payload.clone()));
        }
        Ok(())
    }

    fn modify_before_transmit(
        &self,
        context: &mut BeforeTransmitInterceptorContextMut<'_>,
        _: &RuntimeComponents,
        _: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        let body = context.request_mut().body_mut();
        let inner = std::mem::replace(body, SdkBody::taken());
        *body = SdkBody::from_body_1_x(Moving {
            inner,
            moved: self.moved.clone(),
            sent: Some(Arc::clone(&self.sent)),
        });
        Ok(())
    }

    fn modify_before_deserialization(
        &self,
        context: &mut BeforeDeserializationInterceptorContextMut<'_>,
        _: &RuntimeComponents,
        _: &mut ConfigBag,
    ) -> Result<(), BoxError> {
        let body = context.response_mut().body_mut();
        let inner = std::mem::replace(body, SdkBody::taken());
        let answer = Moving {
            inner,
            moved: self.moved.clone(),
            sent: None,
        };
        *body = SdkBody::from_body_1_x(Limited::new(answer, MAX_ANSWER_BYTES));
        Ok(())
    }
}

struct Moving {
    inner: SdkBody,
    moved: watch::Sender<()>,
    sent: Option<Arc<AtomicU64>>,
}

impl Body for Moving {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        let frame = ready!(Pin::new(&mut self.inner).poll_frame(context));
        self.moved.send_replace(());
        if let (Some(sent), Some(Ok(frame))) = (&self.sent, &frame) {
            let bytes = frame.data_ref().map_or(0, Bytes::len);
            sent.fetch_add(bytes as u64, Ordering::Relaxed);
        }
        Poll::Ready(frame)
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}
