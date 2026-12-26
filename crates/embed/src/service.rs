use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use fastembed::{
    InitOptionsUserDefined, Pooling, RerankInitOptionsUserDefined, TextEmbedding, TextRerank,
    TokenizerFiles, UserDefinedEmbeddingModel, UserDefinedRerankingModel,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Semaphore;

use crate::DIMENSIONS;

const MAX_INPUTS: usize = 64;
const MAX_TEXT_CHARS: usize = 16_000;
const MAX_TOKENS: usize = 512;
const QUEUE: usize = 8;
const BATCH: usize = 16;

struct State_ {
    model: Mutex<TextEmbedding>,
    reranker: Option<Mutex<TextRerank>>,
    queue: Semaphore,
    key: Option<String>,
    name: String,
}

#[derive(Deserialize)]
struct Body {
    input: Value,
    dimensions: Option<usize>,
}

fn setting(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_owned())
}

fn read(directory: &Path, name: &str) -> Result<Vec<u8>, String> {
    std::fs::read(directory.join(name)).map_err(|error| format!("{name}: {error}"))
}

fn load(directory: &Path, pooling: Pooling) -> Result<TextEmbedding, String> {
    let tokenizer = tokenizer_files(directory)?;
    let onnx = read(directory, &setting("EMBED_ONNX_FILE", "model.onnx"))?;
    let model = UserDefinedEmbeddingModel::new(onnx, tokenizer).with_pooling(pooling);
    let options = InitOptionsUserDefined::new().with_max_length(MAX_TOKENS);
    TextEmbedding::try_new_from_user_defined(model, options).map_err(|error| error.to_string())
}

fn tokenizer_files(directory: &Path) -> Result<TokenizerFiles, String> {
    Ok(TokenizerFiles {
        tokenizer_file: read(directory, "tokenizer.json")?,
        config_file: read(directory, "config.json")?,
        special_tokens_map_file: read(directory, "special_tokens_map.json")?,
        tokenizer_config_file: read(directory, "tokenizer_config.json")?,
    })
}

fn load_reranker(directory: &Path) -> Result<TextRerank, String> {
    let onnx = read(directory, &setting("RERANK_ONNX_FILE", "model.onnx"))?;
    let model = UserDefinedRerankingModel::new(onnx, tokenizer_files(directory)?);
    let options = RerankInitOptionsUserDefined::default().with_max_length(MAX_TOKENS);
    TextRerank::try_new_from_user_defined(model, options).map_err(|error| error.to_string())
}

#[derive(Deserialize)]
struct RerankBody {
    query: String,
    documents: Vec<String>,
}

async fn rerank(
    State(state): State<Arc<State_>>,
    headers: HeaderMap,
    Json(body): Json<RerankBody>,
) -> Result<Json<Value>, StatusCode> {
    if !authorised(&state, &headers) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if state.reranker.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }
    let fits = !body.documents.is_empty()
        && body.documents.len() <= MAX_INPUTS
        && body.query.chars().count() <= MAX_TEXT_CHARS
        && body
            .documents
            .iter()
            .all(|d| d.chars().count() <= MAX_TEXT_CHARS);
    if !fits {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let permit = state
        .queue
        .try_acquire()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    let worker = Arc::clone(&state);
    let ranked = tokio::task::spawn_blocking(move || {
        let Some(lock) = &worker.reranker else {
            return None;
        };
        let mut model = lock.lock().unwrap_or_else(PoisonError::into_inner);
        model
            .rerank(body.query.clone(), &body.documents, false, Some(BATCH))
            .ok()
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    drop(permit);
    let results: Vec<Value> = ranked
        .iter()
        .map(|found| json!({"index": found.index, "relevance_score": found.score}))
        .collect();
    Ok(Json(json!({"results": results})))
}

fn normalised(mut vector: Vec<f32>, dimensions: usize) -> Vec<f32> {
    vector.truncate(dimensions);
    let norm = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 0.0 {
        vector.iter_mut().for_each(|v| *v /= norm);
    }
    vector
}

fn texts_of(input: &Value) -> Option<Vec<String>> {
    let texts: Vec<String> = match input {
        Value::String(text) => vec![text.clone()],
        Value::Array(items) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned))
            .collect::<Option<_>>()?,
        _ => return None,
    };
    let fits = !texts.is_empty()
        && texts.len() <= MAX_INPUTS
        && texts.iter().all(|t| t.chars().count() <= MAX_TEXT_CHARS);
    fits.then_some(texts)
}

fn same(left: &str, right: &str) -> bool {
    left.len() == right.len()
        && left
            .bytes()
            .zip(right.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

fn authorised(state: &State_, headers: &HeaderMap) -> bool {
    let Some(key) = &state.key else {
        return true;
    };
    headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|given| same(given, key))
}

async fn embeddings(
    State(state): State<Arc<State_>>,
    headers: HeaderMap,
    Json(body): Json<Body>,
) -> Result<Json<Value>, StatusCode> {
    if !authorised(&state, &headers) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let texts = texts_of(&body.input).ok_or(StatusCode::UNPROCESSABLE_ENTITY)?;
    let dimensions = body.dimensions.unwrap_or(DIMENSIONS).clamp(1, DIMENSIONS);
    let permit = state
        .queue
        .try_acquire()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    let worker = Arc::clone(&state);
    let vectors = tokio::task::spawn_blocking(move || {
        let mut model = worker.model.lock().unwrap_or_else(PoisonError::into_inner);
        model.embed(&texts, Some(BATCH))
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    drop(permit);
    let data: Vec<Value> = vectors
        .into_iter()
        .enumerate()
        .map(|(index, vector)| {
            json!({"object": "embedding", "index": index, "embedding": normalised(vector, dimensions)})
        })
        .collect();
    Ok(Json(
        json!({"object": "list", "model": state.name, "data": data}),
    ))
}

fn fail(message: &str) -> ExitCode {
    let _ = writeln!(std::io::stderr(), "{message}");
    ExitCode::from(2)
}

pub async fn run() -> ExitCode {
    let directory = PathBuf::from(setting("EMBED_MODEL_DIR", "/models/model"));
    let pooling = if setting("EMBED_POOLING", "cls") == "mean" {
        Pooling::Mean
    } else {
        Pooling::Cls
    };
    let model = match load(&directory, pooling) {
        Ok(model) => model,
        Err(error) => return fail(&format!("the model could not be loaded: {error}")),
    };
    let reranker = match std::env::var("RERANK_MODEL_DIR") {
        Ok(directory) => match load_reranker(Path::new(&directory)) {
            Ok(model) => Some(Mutex::new(model)),
            Err(error) => return fail(&format!("the reranker could not be loaded: {error}")),
        },
        Err(_) => None,
    };
    let state = Arc::new(State_ {
        model: Mutex::new(model),
        reranker,
        queue: Semaphore::new(QUEUE),
        key: std::env::var("EMBED_API_KEY")
            .ok()
            .filter(|key| !key.is_empty()),
        name: setting("EMBED_MODEL_NAME", acloud_search::DEFAULT_MODEL),
    });
    let app = Router::new()
        .route("/v1/embeddings", post(embeddings))
        .route("/v1/rerank", post(rerank))
        .with_state(state);
    let listener =
        match tokio::net::TcpListener::bind(setting("EMBED_LISTEN", "0.0.0.0:8081")).await {
            Ok(listener) => listener,
            Err(error) => return fail(&error.to_string()),
        };
    match axum::serve(listener, app).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&error.to_string()),
    }
}
