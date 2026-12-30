# Meaning search: the embed container

Off by default. Word and title search work without it.

1. The database needs pgvector. The published image `ghcr.io/a-cloud-dev/a.cloud-db` has pgvector 0.8.4 (`deploy/Dockerfile.db`, the download is verified against its pinned sha256); `deploy/compose.yml` uses it by default.
2. Put the model files of `granite-embedding-97m-multilingual-r2` (Apache-2.0) in `deploy/models/embed/`: `model.onnx`, `tokenizer.json`, `config.json`, `special_tokens_map.json`, `tokenizer_config.json`. Nothing is downloaded at run time.
3. Build and start it from the folder of a.cloud. The image is not published, the first start builds it:

```sh
docker compose -f deploy/compose.yml -f deploy/compose.embed.yml --profile embed up -d --build embed acloud
```

4. As administrator open Search in the administration (or `PUT /admin/search/settings`) and switch meaning search on. Choose the local embedder, not a remote endpoint.

A remote OpenAI-compatible endpoint sends the text of every indexed chunk to that service. The administrator must confirm this explicitly, the confirmation is audited, and what apps store stays excluded unless it is listed.

The service speaks `POST /v1/embeddings` with `{model, input, dimensions}`, answers 384 dimensions, 429 when its queue is full, and checks `EMBED_API_KEY` as a bearer token when set.

While `EMBED_URL` is set, `EMBED_API_KEY` belongs to that service and is never sent to an endpoint an administrator types in. An endpoint outside the server must use https.
