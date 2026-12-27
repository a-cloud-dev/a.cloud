use std::convert::Infallible;
use std::io::{Error, ErrorKind, IoSlice, Result};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::response::Response;
use hyper::Request;
use hyper::body::{Body as HttpBody, Frame, Incoming, SizeHint};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::time::Sleep;
use tower::Service;

use super::pace::Pace;

const LEAST_TAKEN: usize = 1024;

#[derive(Default)]
struct Traffic {
    working: usize,
    awaiting_bodies: usize,
    untaken: usize,
    reader: Option<Waker>,
}

#[derive(Clone, Default)]
pub(super) struct Gate(Arc<Mutex<Traffic>>);

impl Gate {
    fn traffic(&self) -> MutexGuard<'_, Traffic> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut Traffic)) {
        let reader = {
            let mut traffic = self.traffic();
            change(&mut traffic);
            traffic.reader.take()
        };
        if let Some(reader) = reader {
            reader.wake();
        }
    }

    fn is_waiting_for_the_client(&self, context: &Context<'_>) -> bool {
        let mut traffic = self.traffic();
        traffic.reader = Some(context.waker().clone());
        traffic.working == 0 || traffic.awaiting_bodies > 0
    }

    fn work(&self) -> Working {
        self.change(|traffic| traffic.working += 1);
        Working(self.clone())
    }

    fn is_waiting_to_be_taken(&self) -> bool {
        self.traffic().untaken > 0
    }

    fn untaken(&self) -> Untaken {
        self.traffic().untaken += 1;
        Untaken(self.clone())
    }

    fn response_body(&self, body: Body) -> Body {
        Body::new(Sent {
            body,
            untaken: self.untaken(),
            gate: self.clone(),
            producing: None,
        })
    }

    fn request_body<B>(&self, body: B, limit: Duration) -> Body
    where
        B: HttpBody<Data = Bytes> + Send + Unpin + 'static,
        B::Error: Into<axum::BoxError>,
    {
        Body::new(Awaited {
            body,
            gate: self.clone(),
            is_awaited: false,
            limit,
            silent_since: None,
            pace: Pace::new(limit),
        })
    }
}

pub(super) fn watched<S>(
    gate: Gate,
    limit: Duration,
    service: S,
) -> impl Service<Request<Incoming>, Response = Response, Error = Infallible, Future: Send>
+ Clone
+ Send
+ 'static
where
    S: Service<Request<Body>, Response = Response, Error = Infallible> + Clone + Send + 'static,
    S::Future: Send,
{
    tower::service_fn(move |request: Request<Incoming>| {
        let working = gate.work();
        let gate = gate.clone();
        let request = request.map(|body| gate.request_body(body, limit));
        let answer = service.clone().call(request);
        async move {
            let response = answer.await?;
            drop(working);
            Ok(response.map(|body| gate.response_body(body)))
        }
    })
}

struct Working(Gate);

impl Drop for Working {
    fn drop(&mut self) {
        self.0.change(|traffic| traffic.working -= 1);
    }
}

struct Untaken(Gate);

impl Drop for Untaken {
    fn drop(&mut self) {
        self.0.traffic().untaken -= 1;
    }
}

struct Part {
    bytes: Bytes,
    _untaken: Untaken,
}

impl AsRef<[u8]> for Part {
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}

struct Awaited<B> {
    body: B,
    gate: Gate,
    is_awaited: bool,
    limit: Duration,
    silent_since: Option<Pin<Box<Sleep>>>,
    pace: Pace,
}

impl<B> Awaited<B> {
    fn mark(&mut self, is_awaited: bool) {
        if self.is_awaited == is_awaited {
            return;
        }
        self.is_awaited = is_awaited;
        self.gate.change(|traffic| {
            if is_awaited {
                traffic.awaiting_bodies += 1;
            } else {
                traffic.awaiting_bodies -= 1;
            }
        });
    }
}

impl<B> Drop for Awaited<B> {
    fn drop(&mut self) {
        self.mark(false);
    }
}

impl<B> HttpBody for Awaited<B>
where
    B: HttpBody<Data = Bytes> + Unpin,
    B::Error: Into<axum::BoxError>,
{
    type Data = Bytes;
    type Error = axum::BoxError;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<std::result::Result<Frame<Bytes>, axum::BoxError>>> {
        let polled = Pin::new(&mut self.body).poll_frame(context);
        self.mark(polled.is_pending());
        if let Poll::Ready(frame) = polled {
            self.silent_since = None;
            let bytes = frame
                .as_ref()
                .and_then(|frame| frame.as_ref().ok()?.data_ref())
                .map(Bytes::len);
            if bytes.is_some_and(|bytes| self.pace.is_too_slow_with(bytes)) {
                return Poll::Ready(Some(Err(Error::from(ErrorKind::TimedOut).into())));
            }
            return Poll::Ready(frame.map(|frame| frame.map_err(Into::into)));
        }
        self.pace.waits();
        let limit = self.limit;
        let timer = self
            .silent_since
            .get_or_insert_with(|| Box::pin(tokio::time::sleep(limit)));
        timer
            .as_mut()
            .poll(context)
            .map(|()| Some(Err(Error::from(ErrorKind::TimedOut).into())))
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

struct Sent {
    body: Body,
    untaken: Untaken,
    gate: Gate,
    producing: Option<Working>,
}

impl HttpBody for Sent {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<std::result::Result<Frame<Bytes>, axum::Error>>> {
        let polled = Pin::new(&mut self.body).poll_frame(context);
        if polled.is_ready() {
            self.producing = None;
        } else if self.producing.is_none() {
            self.producing = Some(self.gate.work());
        }
        let gate = self.untaken.0.clone();
        polled.map_ok(|frame| {
            frame.map_data(|bytes| {
                Bytes::from_owner(Part {
                    bytes,
                    _untaken: gate.untaken(),
                })
            })
        })
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

pub(super) struct IdleReads<S> {
    inner: S,
    gate: Gate,
    limit: Duration,
    silent_since: Option<Pin<Box<Sleep>>>,
    moved: usize,
}

impl<S> IdleReads<S> {
    pub(super) fn new(inner: S, gate: Gate, limit: Duration) -> Self {
        Self {
            inner,
            gate,
            limit,
            silent_since: None,
            moved: 0,
        }
    }

    fn count(&mut self, bytes: usize) {
        self.moved = self.moved.saturating_add(bytes);
        let enough = if self.gate.is_waiting_to_be_taken() {
            LEAST_TAKEN
        } else {
            1
        };
        if self.moved < enough {
            return;
        }
        self.moved = 0;
        if let Some(timer) = self.silent_since.as_mut() {
            timer
                .as_mut()
                .reset(tokio::time::Instant::now() + self.limit);
        }
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for IdleReads<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<Result<()>> {
        let before = buffer.filled().len();
        let read = Pin::new(&mut self.inner).poll_read(context, buffer);
        if read.is_ready() {
            self.count(buffer.filled().len() - before);
            return read;
        }
        if !self.gate.is_waiting_for_the_client(context) {
            self.silent_since = None;
            self.moved = 0;
            return read;
        }
        let limit = self.limit;
        let timer = self
            .silent_since
            .get_or_insert_with(|| Box::pin(tokio::time::sleep(limit)));
        match timer.as_mut().poll(context) {
            Poll::Ready(()) => Poll::Ready(Err(Error::from(ErrorKind::TimedOut))),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for IdleReads<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<Result<usize>> {
        let written = Pin::new(&mut self.inner).poll_write(context, bytes);
        if let Poll::Ready(Ok(taken)) = &written {
            self.count(*taken);
        }
        written
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        slices: &[IoSlice<'_>],
    ) -> Poll<Result<usize>> {
        let written = Pin::new(&mut self.inner).poll_write_vectored(context, slices);
        if let Poll::Ready(Ok(taken)) = &written {
            self.count(*taken);
        }
        written
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.inner).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(context)
    }
}
