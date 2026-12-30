#![expect(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use acloud_embed::{DIMENSIONS, EndpointSource, HttpEmbedder};
use acloud_search::{EmbedKind, Embedder, EmbeddingSettings, Kind, Reranker};
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value, json};

type Seen = Arc<Mutex<Vec<(String, Value)>>>;

async fn handler(
    State(seen): State<Seen>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let inputs = body["input"].as_array().map_or(0, Vec::len);
    seen.lock().expect("lock").push((auth, body.clone()));
    let wrong = body["model"] == "wrong-size";
    let size = if wrong { 3 } else { DIMENSIONS };
    let data: Vec<Value> = (0..inputs)
        .rev()
        .map(|index| json!({"index": index, "embedding": vec![index as f32; size]}))
        .collect();
    Json(json!({"data": data}))
}

async fn ranker(Json(body): Json<Value>) -> Json<Value> {
    let documents = body["documents"].as_array().cloned().unwrap_or_default();
    let results: Vec<Value> = documents
        .iter()
        .enumerate()
        .map(|(index, doc)| json!({"index": index, "relevance_score": if doc == "best" { 9.0 } else { 1.0 }}))
        .collect();
    Json(json!({"results": results}))
}

async fn serve() -> (String, Seen) {
    let seen: Seen = Arc::default();
    let app = Router::new()
        .route("/v1/embeddings", post(handler))
        .route("/v1/rerank", post(ranker))
        .with_state(Arc::clone(&seen));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let url = format!("http://{}/v1", listener.local_addr().expect("addr"));
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (url, seen)
}

fn settings(remote: bool, endpoint: &str) -> EndpointSource {
    let found = EmbeddingSettings {
        enabled: true,
        remote,
        endpoint: endpoint.to_owned(),
        model: "m".to_owned(),
        rerank: false,
        confirmed_by: Some(1),
        kinds: vec![Kind::File],
    };
    Arc::new(move || {
        let found = found.clone();
        Box::pin(async move { Ok(found) })
    })
}

#[tokio::test]
async fn texts_go_to_the_local_url_with_the_key_and_come_back_in_order() {
    let (url, seen) = serve().await;
    let embedder = HttpEmbedder::new(
        settings(false, "http://ignored.invalid"),
        Some(url),
        Some("secret".to_owned()),
    );
    let texts: Vec<String> = (0..3).map(|n| format!("text {n}")).collect();
    let vectors = embedder
        .embed("granite", EmbedKind::Passage, &texts)
        .await
        .expect("vectors");
    assert_eq!(vectors.len(), 3);
    assert_eq!(vectors[2][0], 2.0);
    let calls = seen.lock().expect("lock");
    assert_eq!(calls[0].0, "Bearer secret");
    assert_eq!(calls[0].1["model"], "granite");
    assert_eq!(calls[0].1["dimensions"], DIMENSIONS);
}

#[tokio::test]
async fn the_admin_endpoint_is_used_only_when_remote_is_on() {
    let (url, seen) = serve().await;
    let own = Some("http://127.0.0.1:1/v1".to_owned());
    let embedder = HttpEmbedder::new(settings(true, &url), own, Some("local".to_owned()));
    embedder
        .embed("m", EmbedKind::Query, &["x".to_owned()])
        .await
        .expect("vectors");
    let calls = seen.lock().expect("lock").clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].0, "",
        "the key of the local service left the server"
    );
    let only_remote = HttpEmbedder::new(settings(true, &url), None, Some("theirs".to_owned()));
    only_remote
        .embed("m", EmbedKind::Query, &["x".to_owned()])
        .await
        .expect("vectors");
    assert_eq!(seen.lock().expect("lock")[1].0, "Bearer theirs");
    let local_only = HttpEmbedder::new(settings(false, &url), None, None);
    assert!(
        local_only
            .embed("m", EmbedKind::Query, &["x".to_owned()])
            .await
            .is_err()
    );
}

#[tokio::test]
async fn wrong_dimensions_and_unreachable_endpoints_are_refused() {
    let (url, _) = serve().await;
    let embedder = HttpEmbedder::new(settings(false, ""), Some(url), None);
    assert!(
        embedder
            .embed("wrong-size", EmbedKind::Passage, &["x".to_owned()])
            .await
            .is_err()
    );
    let dead = HttpEmbedder::new(
        settings(false, ""),
        Some("http://127.0.0.1:1/v1".to_owned()),
        None,
    );
    assert!(
        dead.embed("m", EmbedKind::Passage, &["x".to_owned()])
            .await
            .is_err()
    );
    let scheme = HttpEmbedder::new(settings(true, "file:///etc/passwd"), None, None);
    assert!(
        scheme
            .embed("m", EmbedKind::Passage, &["x".to_owned()])
            .await
            .is_err()
    );
}

#[tokio::test]
async fn scores_come_back_aligned_with_the_documents() {
    let (url, _) = serve().await;
    let embedder = HttpEmbedder::new(settings(false, ""), Some(url), None);
    let documents = vec!["x".to_owned(), "best".to_owned(), "y".to_owned()];
    let scores = embedder
        .rerank("m", "query", &documents)
        .await
        .expect("scores");
    assert_eq!(scores, vec![1.0, 9.0, 1.0]);
}

#[tokio::test]
async fn a_stored_endpoint_without_https_gets_no_text() {
    let settings = settings(true, "http://embed.example/v1");
    let embedder = HttpEmbedder::new(settings, None, Some("secret".to_owned()));

    let sent = embedder
        .embed("m", EmbedKind::Query, &["x".to_owned()])
        .await;

    let said = sent
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(said.contains("https"), "{said}");
}

#[tokio::test]
async fn a_user_part_does_not_make_an_address_of_this_machine() {
    let settings = settings(true, "http://localhost:x@embed.example/v1");
    let embedder = HttpEmbedder::new(settings, None, Some("secret".to_owned()));

    let sent = embedder
        .embed("m", EmbedKind::Query, &["x".to_owned()])
        .await;

    let said = sent
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(!said.contains("did not answer"), "{said}");
}
