# Meaning search: the embed container

Off by default. Word and title search work without it.

1. The database needs pgvector. The published image `ghcr.io/a-cloud-dev/a.cloud-db` has pgvector 0.8.1 (`deploy/Dockerfile.db`, the download is verified against its pinned sha256); `deploy/compose.yml` uses it by default.
2. Put the model files of `granite-embedding-97m-multilingual-r2` (Apache-2.0) in `deploy/models/embed/`: `model.onnx`, `tokenizer.json`, `config.json`, `special_tokens_map.json`, `tokenizer_config.json`. Nothing is downloaded at run time.
3. Start with `docker compose -f compose.yml -f compose.embed.yml --profile embed up -d`.
4. As administrator open Search in the administration (or `PUT /admin/search/settings`) and switch meaning search on. Choose the local embedder, not a remote endpoint.

A remote OpenAI-compatible endpoint sends the text of every indexed chunk to that service. The administrator must confirm this explicitly, the confirmation is audited, and mail and chat stay excluded unless they are listed.

The service speaks `POST /v1/embeddings` with `{model, input, dimensions}`, answers 384 dimensions, 429 when its queue is full, and checks `EMBED_API_KEY` as a bearer token when set.
