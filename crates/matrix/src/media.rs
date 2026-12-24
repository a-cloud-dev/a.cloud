use acloud_core::{chat::Media, client_body};
use axum::Json;
use axum::body::Body;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::Response;
use bytes::Bytes;
use futures_util::Stream;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::{ApiError, ApiResult};
use crate::extract::Session;
use crate::limits::Bucket;
use crate::state::Matrix;

pub const UPLOAD_LIMIT: i64 = acloud_core::capabilities::MAX_UPLOAD_BYTES.cast_signed();
pub const QUOTA_PER_USER: i64 = 2 * 1024 * 1024 * 1024;
const INLINE_TYPES: [&str; 12] = [
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/avif",
    "audio/mpeg",
    "audio/ogg",
    "audio/wav",
    "audio/webm",
    "video/mp4",
    "video/webm",
    "application/pdf",
];

#[derive(Deserialize)]
pub struct UploadQuery {
    filename: Option<String>,
}

pub fn mxc(server: &str, media_id: &str) -> String {
    format!("mxc://{server}/{media_id}")
}

pub fn media_id_of(uri: &str) -> Option<&str> {
    uri.strip_prefix("mxc://")?
        .split_once('/')
        .map(|found| found.1)
}

pub fn is_image(mime: &str) -> bool {
    INLINE_TYPES[..5].contains(&mime)
}

pub fn clean_type(declared: &str) -> String {
    let base = declared
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if base.is_empty() || !base.contains('/') || base.len() > 100 {
        "application/octet-stream".to_owned()
    } else {
        base
    }
}

impl Matrix {
    pub async fn store_upload<S, E>(
        &self,
        user_id: i64,
        content_type: &str,
        filename: Option<&str>,
        chunks: S,
    ) -> ApiResult<Media>
    where
        S: Stream<Item = Result<Bytes, E>>,
        E: Into<Box<dyn std::error::Error + Send + Sync>>,
    {
        self.limits.hit(Bucket::Upload, &user_id.to_string())?;
        let used = self.cloud.chat.media_bytes_of(user_id).await?;
        let room = QUOTA_PER_USER - used;
        if room <= 0 {
            return Err(ApiError::new(
                axum::http::StatusCode::FORBIDDEN,
                "M_RESOURCE_LIMIT_EXCEEDED",
                "Your media quota is used up",
            ));
        }
        self.cloud
            .chat
            .store_media(
                user_id,
                &clean_type(content_type),
                filename,
                chunks,
                Some(room.min(UPLOAD_LIMIT)),
            )
            .await
            .map_err(|error| match error {
                acloud_core::Error::QuotaExceeded => ApiError::too_large("The upload is too large"),
                other => other.into(),
            })
    }

    pub async fn media_response(
        &self,
        user_id: i64,
        media_id: &str,
        headers: &HeaderMap,
    ) -> ApiResult<Response> {
        if !self.cloud.chat.media_visible_to(user_id, media_id).await? {
            return Err(ApiError::not_found("Media not found"));
        }
        let media = self.cloud.chat.media(media_id).await?;
        let size = u64::try_from(media.size).unwrap_or(0);
        let etag = format!("\"{}\"", media.blob);
        if headers
            .get(header::IF_NONE_MATCH)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.contains(&etag))
        {
            return build(
                Response::builder().status(304).header(header::ETAG, etag),
                Body::empty(),
            );
        }
        let inline = INLINE_TYPES.contains(&media.content_type.as_str());
        let name = media
            .filename
            .as_deref()
            .unwrap_or("file")
            .replace(['"', '\\', '/', '\r', '\n'], "_");
        let disposition = format!(
            "{}; filename=\"{name}\"",
            if inline { "inline" } else { "attachment" }
        );
        let stream = self.cloud.chat.read_media(&media, 0, size).await?;
        build(
            Response::builder()
                .header(header::CONTENT_TYPE, &media.content_type)
                .header(header::CONTENT_LENGTH, size)
                .header(header::ETAG, etag)
                .header(header::CONTENT_DISPOSITION, disposition)
                .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
                .header(header::CACHE_CONTROL, "private, max-age=3600")
                .header(
                    header::CONTENT_SECURITY_POLICY,
                    "sandbox; default-src 'none'; media-src 'self'; img-src 'self'",
                )
                .header(
                    axum::http::HeaderName::from_static("cross-origin-resource-policy"),
                    HeaderValue::from_static("cross-origin"),
                ),
            Body::from_stream(stream),
        )
    }
}

impl Matrix {
    async fn rendered_thumbnail(
        &self,
        session: &Session,
        media_id: &str,
        wanted: &Dimensions,
    ) -> ApiResult<Option<Response>> {
        let Some(render) = self.config.thumbnailer.clone() else {
            return Ok(None);
        };
        if !self
            .cloud
            .chat
            .media_visible_to(session.user_id, media_id)
            .await?
        {
            return Err(ApiError::not_found("Media not found"));
        }
        let media = self.cloud.chat.media(media_id).await?;
        let size = if wanted.width.max(wanted.height).unwrap_or(0) > 256 {
            1024
        } else {
            256
        };
        let source = self.cloud.files.blobs().path(&media.blob)?;
        let Some(bytes) =
            render(source, media.blob.clone(), size, media.content_type.clone()).await
        else {
            return Ok(None);
        };
        build(
            Response::builder()
                .header(header::CONTENT_TYPE, "image/webp")
                .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
                .header(header::CACHE_CONTROL, "private, max-age=3600"),
            Body::from(bytes),
        )
        .map(Some)
    }
}

fn build(builder: axum::http::response::Builder, body: Body) -> ApiResult<Response> {
    builder
        .body(body)
        .map_err(|error| ApiError::unknown(error.to_string()))
}

pub async fn upload(
    State(matrix): State<Matrix>,
    session: Session,
    Query(query): Query<UploadQuery>,
    request: Request,
) -> ApiResult {
    let content_type = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let media = matrix
        .store_upload(
            session.user_id,
            &content_type,
            query.filename.as_deref(),
            client_body(request.into_body().into_data_stream()),
        )
        .await?;
    let server = matrix.server_name().await?;
    matrix
        .audit_session(
            &session,
            "chat.media.upload",
            "chat_media",
            &media.media_id,
            &[("size", &media.size.to_string())],
        )
        .await;
    Ok(Json(
        json!({ "content_uri": mxc(&server, &media.media_id) }),
    ))
}

pub async fn config(_session: Session) -> Json<Value> {
    Json(json!({ "m.upload.size": UPLOAD_LIMIT }))
}

pub async fn download(
    State(matrix): State<Matrix>,
    session: Session,
    headers: HeaderMap,
    Path((server, media_id)): Path<(String, String)>,
) -> ApiResult<Response> {
    serve(&matrix, &session, &headers, &server, &media_id).await
}

pub async fn download_named(
    State(matrix): State<Matrix>,
    session: Session,
    headers: HeaderMap,
    Path((server, media_id, _name)): Path<(String, String, String)>,
) -> ApiResult<Response> {
    serve(&matrix, &session, &headers, &server, &media_id).await
}

async fn serve(
    matrix: &Matrix,
    session: &Session,
    headers: &HeaderMap,
    server: &str,
    media_id: &str,
) -> ApiResult<Response> {
    if server != matrix.server_name().await? {
        return Err(ApiError::not_found("Media not found"));
    }
    matrix
        .media_response(session.user_id, media_id, headers)
        .await
}

#[derive(Deserialize)]
pub struct Dimensions {
    width: Option<u32>,
    height: Option<u32>,
}

pub async fn thumbnail(
    State(matrix): State<Matrix>,
    session: Session,
    headers: HeaderMap,
    Query(wanted): Query<Dimensions>,
    Path((server, media_id)): Path<(String, String)>,
) -> ApiResult<Response> {
    if server != matrix.server_name().await? {
        return Err(ApiError::not_found("Media not found"));
    }
    let media = matrix.cloud.chat.media(&media_id).await?;
    if !is_image(&media.content_type) {
        return Err(ApiError::not_found("Only images have thumbnails"));
    }
    if let Some(rendered) = matrix
        .rendered_thumbnail(&session, &media_id, &wanted)
        .await?
    {
        return Ok(rendered);
    }
    matrix
        .media_response(session.user_id, &media_id, &headers)
        .await
}
