# Search: one box for everything

One search over files and their content (office documents, PDFs), people and the entries that plugins add, with optional meaning search. Sections 3 to 7 are the design of 2026-12-16 with its measurements.

Marks: **[V]** verified by reading a source or running something when this was designed, **[A]** assumption or knowledge not re-checked.

## 1. Decisions

1. **PostgreSQL only by default**: `tsvector` (German and English) for words, `pg_trgm` for prefix, substring and typos, `pgvector` HNSW for meaning, fused by reciprocal rank (RRF). No second datastore, no sync drift, backup and restore are the existing ones.
2. **One chunk table in `crates/search`**, all SQL there. Text and vector rows are immutable; permissions are not stored per chunk but resolved at query time (see 4).
3. **Permissions twice**: the index pre-filters by container ("locators") the person can reach, then the owning domain re-verifies every hit before a title or snippet is read. A stale index can only miss results, never leak.
4. **Embeddings**: `granite-embedding-97m-multilingual-r2` (Apache-2.0, 384 dimensions, German and English) as the default, run through ONNX Runtime in an optional `embed` service container; optional upgrade to the 311M model (768 dimensions, truncated to 384) or an admin-configured OpenAI-compatible endpoint (with a privacy consent). Vectors stored as `halfvec(384)`.
5. **Hybrid in two lanes**: words and meaning run as parallel queries, fused in Rust; a cross-encoder reranker on the top 30 is optional and off by default.
6. **Indexing by a transactional outbox** written in the same transaction as the domain change; workers claim with `FOR UPDATE SKIP LOCKED`; text and permission changes are searchable within seconds, vectors within minutes; embeddings are cached by content hash and model version.
7. **The framework's `search` feature is not used for the index** (it is model-bound, key-only, single-type, English-only full text, scalar filters, global embedder), see 2. Its RRF formula equals ours; its `Vector` type and the HNSW migration helper are the only overlap.
8. **Scale-out** in this order: `halfvec` and partial indexes, search on a read replica with verification on the primary, hash partitions of `chunk` with fan-out, an optional external engine behind one trait. Tantivy per replica is rejected as a default.
9. **Cost**: 1M chunks take about 5.1 GB on disk with `vector(384)` (measured) and about 3.5 GB with `halfvec` (derived); embedding them costs about 4 to 8 hours on four cores. Embedding, not querying, is the expensive part, so it is lazy, rate-limited and optional.

## 2. Framework first: `laravel-rust` 0.3.0 `search` [V]

Read: `docs/search.md` in full, and the source of `laravel-rust-search-0.3.0` (`engine.rs`, `semantic.rs`, `sync.rs`, `filter.rs`, `index.rs`, `config.rs`) plus the SQL builder in `laravel-rust-database-0.3.0`.

What it offers: model-bound search (`#[model(searchable)]`, `Post::search(q)`), engines `database`, Meilisearch, Typesense, Turbopuffer, `discard`, custom engines through `trait Engine { upsert, delete, search, flush, sync_index, delete_index }`, semantic and hybrid search (`.semantic()`, `.hybrid().weights(..)`, weighted RRF with constant 60 and 1,000 fused keys in `semantic.rs`), an embedder registered with `app.search().embed_with(|texts| ..)` called in batches of 100, sync after model events and `search::sync`, queued syncs with 5 s debounce and a cache lock per row.

What we take: nothing of the index. We take the ideas that match ours: RRF with k = 60 (same formula as 5 below), debounce-then-read-current-state sync (a late or repeated job still leaves the index right: `sync.rs` header), `search:import`-style full re-embedding after a model change, `Vector` as the type of vectors and the `vector_index` helper (cosine HNSW) in the schema builder.

Where it cannot do what we need, with evidence:

| Need | Framework | Evidence |
| --- | --- | --- |
| One query across types | One index per model; a search returns keys of one model | `Engine::search(&self, index, search) -> Hits` with `keys: Vec<Json>`; `Search` has no type dimension |
| Permission filter | Filters are `Eq, Ne, Lt, Le, Gt, Ge, In, NotIn` on one scalar field; no OR across fields, no array overlap, "Compound conditions are not supported on search queries"; the only OR is a raw engine `filter` string that replaces all generated filters (docs: "Engine options") | `filter.rs` `Operator`; docs |
| Our writes fire its sync | Sync hooks `Created`, `Updated`, `Deleted` of framework models; our core writes with sqlx, uses no models | `sync.rs` imports `crate::model::{Created, Updated, Deleted}`; core has no `laravel` dependency |
| Chunking | One document per row, one embedding per row; `embedding_input()` returns one string; Meilisearch embeds only the first 400 bytes | docs "Customizing the embedded text", "Meilisearch" |
| German stemming | The `database` engine calls `db::search(fields, terms)` without a language; the builder defaults to `english`; no `language` appears anywhere in the search crate | `engine.rs` `database::query`, `builder/compile.rs:1588`, grep `language` in the search crate: no hit |
| Snippets and scores | Returns models by key; only external engines can expose raw JSON through `raw()`; the `database` engine fails on `options` or `raw` | docs "Engine options" |
| Vector index choice | `vector_index` is cosine HNSW on `vector`; no `halfvec`, no partial index, no `ef_search` or iterative scan setting | `schema/compile.rs:537` |
| Transactional outbox | Sync runs after commit, errors are reported but do not fail the write; a crash between commit and sync loses the update until `search:import` | docs "Keeping the index in sync" |
| Embedder | One global function `Vec<String> -> Vec<Vector>`, one dimension per model struct | `semantic.rs` `embed()` |

Conclusion: a bypass of the framework's search is justified and needs an allowlist entry in `cargo xtask verify` with this table as the reason (AGENTS.md rule 3). What stays framework: routes, `#[laravel::query]` for `?q=`, Inertia page props, ticks and console commands for workers, validation, rate limits. A custom `Engine` would not help: it would still be per model and key-only.

## 3. Why PostgreSQL alone

Tantivy would be a second source of truth per replica, with the permissions copied into it and kept in step. Meilisearch, Typesense and OpenSearch would add a container, a second backup and the same copy of the permissions. PostgreSQL answers prefix queries in 3 ms p50 (6.2), so the gain would not pay for that.

## 4. Permissions: the hard part

### 4.1 Principles

1. **Never reveal a title or snippet one may not see.** Title, path, snippet and sender are read only for hits the owning domain has confirmed. The path begins at what the person can see, as the breadcrumbs do: the own home, the shared folder, the team folder, or the folder of an agent's key. `in:` looks at that same part and nothing above it, and the text given to the embedding model holds the title and the words, never the path. When two shared folders have the same name, the second is shown as "Plans (2)"; `in:` compares with its real name "Plans".
2. **The index is a filter for speed; the domain is the authority.** Pre-filter in the database by locators (4.2), then call the domain's own check for the surviving top candidates. If the two disagree, the hit is dropped. Stale index data therefore costs recall, never safety.
3. **Fail closed on revocation.** Deleting, unsharing, removing a group member must hide results at once: verification covers this immediately (reads the live rights), the outbox then fixes the index within seconds.
4. **Counts and facets come only from hits that were confirmed** and that are reachable from the place of the person (`Among`). A hit that was taken out leaves no trace: not in a count, not in "more", not in a suggestion. At most 50 hits of a kind are checked, so counts are labelled approximate.
5. **What a person may not see takes no place.** Each lane asks for candidates, drops the ones its source hides, and if places stayed empty, asks once more for ten times as many without those it has seen. So its 100 places (50 for meaning) hold visible hits. It looks at 1,100 candidates at most (550 for meaning), so that a person who may read nothing does not make every search walk the whole index. The price: a hit the person may see is missed if more than 1,100 hidden ones rank before it (550 for meaning); more words in the query find it. Paths that are closed at this place are left out by the query itself. The check before the answer stays as a second lock.

### 4.2 Why not an ACL array on every chunk

I first built the obvious design, `acl int4[]` per chunk with GIN, and measured it [V]:

- Reading is excellent: the planner picks the right path alone (6.2).
- **Writing is not**: a share change that touches 10,000 chunks took **40 s** (4 ms per chunk), unshare **36 s**. An `UPDATE` of an indexed column cannot be a HOT update, so each chunk is rewritten (row with text, `tsv` and vector) and re-inserted into every index including HNSW.

So permissions must not live in rows that carry vectors. Design:

- Every chunk carries immutable **locators**: `bigint[]`, each `(kind << 56) | container_id`, naming the places it lives: for a file the ids of the folders on its path (plus the owner home); a plugin entry is its own document. A GIN index serves `locators && $granted`.
- The query carries `$granted`: the containers the person can reach **right now**, resolved by each domain from live rights at request time (files: the existing `my_shares` and `grant_bits` SQL in `files/sql/search.sql`; team folders and groups resolve to folders and members here).
- Therefore **share, unshare, group membership and team-folder changes need no reindexing at all**: they change what `$granted` returns. Only a move of a file or folder between containers rewrites the locators of its chunks (rare, bounded by the moved subtree, done by the outbox).
- A size sanity check: a person with 3,000 containers sends a 3,000-element array; that is fine. Above a few tens of thousands the domain returns the complement shape (own plus public) and the verification step does the rest [A].
- **Exceptions below container level** (files with their own link share, plugin entries) are indexed with a document locator `(kind, doc_id)` instead of the container locator, and found only through `$granted_docs` (the person's explicit document grants, small by nature). Changing a restriction rewrites that one document's chunks. Public and link markers: organisation-wide content carries the locator `ORG` which every signed-in person is granted; link shares are never searchable by the link holder (a link is not a person).

Measured filter cost with a container stand-in (`owner = ANY(k ids)`), same table: see 6.2; it equals the array design at query time and removes the write cost.

### 4.3 Per-type rules

| Type | Container (locator) | Resolved by | Special rules |
| --- | --- | --- | --- |
| Files | owner home and each ancestor folder | existing `grants` CTE (`crates/files/src/listing`) | trashed hidden at once (verify), versions not indexed, files in team folders follow its rights |
| People | the directory | everybody signed in, minus disabled and team accounts | no vector; names by trigram |
| Plugin | one locator per entry | the entry rows of the plugin, checked against live rights | hidden where the zone rules forbid the app |

### 4.4 Verification

Each kind of hit has a `Source` (`crates/search/src/source.rs`, the sources in `crates/core/src/sources`). Its `visible` returns only the ids the person may see now, with one query for the top candidates; entries of apps go through `capabilities::visible_entries`. `sealed` names the ids whose text the person may not read: they are found by name, never by their text or meaning. The caller hands in its own `Ctx`: an agent with a key searches only the folders of its key and finds no entries of apps. Files, people and apps closed in the network zone of the caller take no part: `Cloud::find_in_trust` is the one way in for the web, the assistant and agents over MCP. A caller of MCP whose zone is not known counts as outside. A kind without a source and a source that fails give no hits; the answer names the kind that failed. Snippets (`ts_headline`) are computed after verification. Cost measured: `ts_headline` for 20 hits adds under 1 ms p50 [V].

### 4.5 Tests that must exist

1. Oracle test: a generated world (users, groups, nested folders, shares, team folders, private events); for every user and every query of a fixed set, **hits are a subset of what the domain oracle allows**; with the index deliberately stale (permission change applied, worker not run) the subset still holds.
2. Canary test: documents contain a unique string; for all users without access, no endpoint (`/search` all modes, suggestions, "Fragen" context, errors, facets, logs) contains the canary or the hidden title.
3. Revocation: unshare, remove group member, trash, delete account: hit disappears in the very next request without a worker running.
5. Two replicas, two workers: no chunk is indexed twice, none lost (kill a worker mid-batch).
6. Property test on the operator parser: no operator can widen scope (for example `in:` or `von:` only narrows).

## 5. Query path

```
q  -> parse operators (von:, typ:, in:, vor:, nach:, "phrases", -word, dates)
   -> grants: per type, in parallel, from the domains (4.2)
   -> lanes in parallel (each its own query on the pool):
        T  titles, names, subjects: prefix tsquery + trigram, typo tolerant
        W  body words: tsvector German and English, capped candidates, ts_rank_cd
        V  meaning: halfvec HNSW (query embedded by the embed service, 100 ms budget, else skipped)
   -> RRF fusion in Rust (k = 60, weights T 1.5, W 1.0, V 1.0), group by document, best chunk per document
   -> verify top 50 per type (4.4), then snippets
   -> optional cross-encoder on the top 30
```

Decisions with evidence:

- **Language**: each chunk is indexed with the configuration of its detected language (`german` or `english`; others fall back to `simple`), stored as `lang`. A query is built as `websearch_to_tsquery('german', q) || websearch_to_tsquery('english', q)`; this handled mixed German and English content in the benchmark [V]. PostgreSQL ships `german`, `english`, French, Spanish and other Snowball configurations [V `pg_ts_config`] and `unaccent` is available [V]. German compounds (`Rechnungsnummer`) are not split by Snowball; the title lane covers them by trigram, and `unaccent` plus a dictionary of compounds is a later refinement.
- **Capping the word lane**: ranking all matches of a very common word is the only pathological query (p95 529 ms, p99 1,008 ms). Taking at most 2,000 candidates before ranking brought p99 to 100 ms and left mid-frequency queries unchanged [V]. Very common words carry no information anyway; the cap is part of the query, not a setting.
- **Fusion in Rust, not in SQL**: fusing in one SQL ran the lanes sequentially (hybrid p50 77 ms); as parallel queries the cost is that of the slowest lane (kNN with limit 50: 58 ms, words: 19 ms) [V]. The framework's RRF (`semantic.rs`) is the same formula.
- **Meaning lane cutoff**: the nearest neighbours of a query are returned only when their cosine distance is below 0.85 (similarity above 0.15). Without it the lane always filled its quota with whatever was closest, so a search for "cat food" also listed an empty "Home" page. 0.15 removes unrelated text and keeps weak paraphrases; it is to be checked against the chosen production model before it is raised.
- **Instant mode** (while typing) runs lane T only plus a cached "recent items" list, never W or V: no embedding, no ranking of bodies. Target p95 below 40 ms end to end on the server.
- **Time limits**: every lane ends after 200 ms in instant mode and 400 ms in full mode. What was cut off is named in `late`, and the page offers "Search longer", which asks once more with `longer=true` and 5 s per lane. The assistant and `/mcp` always ask that way, because they cannot press the button.
- **Reranker** (optional): a multilingual cross-encoder (for example `bge-reranker-v2-m3`, MIT, 568M parameters [A, model card not read]) on the top 30 costs hundreds of milliseconds on CPU [A]; off by default, on in the full results page only when the admin enables it. Not measured.

## 6. Measurements

### 6.1 Setup [V]

- Machine: 4 vCPU Intel Xeon 2.3 GHz (AVX-512, VNNI), 16 GB RAM, shared with other agents. **Load average was 3 to 22 during the runs; every latency below is pessimistic and noisy.** PostgreSQL 16.15 with default `shared_buffers = 128MB`, `work_mem = 4MB` (not tuned; the 12 GB of OS cache held the data), pgvector 0.8.1 built from source (apt has 0.6.0), database `searchbench`, dropped at the end.
- Corpus: **1,000,000 chunks**. 9,489 are real text of public-domain books from Project Gutenberg (17 books; German: Faust, Die Verwandlung, Effi Briest, Kabale und Liebe, Werther, Zarathustra, Buddenbrooks, a Kunstdenkmäler handbook; English: Pride and Prejudice, Moby Dick, Alice, Frankenstein, Sherlock Holmes, Dracula, A Tale of Two Cities, Great Expectations, Gambler's World), cut at paragraph boundaries into chunks of about 700 characters. The rest are synthetic chunks of 50 to 110 words drawn from the real word frequencies of those books (50 percent German, 50 percent English), so posting lists have realistic sizes; they are not meaningful text. 542 MB of text, 270k distinct ACL sets.
- Vectors: **synthetic**, 384 dimensions, 3,000 Gaussian clusters, normalised; the first 200k are what the quantisation test used. Recall figures therefore show the index and filter behaviour, not model quality.
- Permissions: 10,000 users, 500 groups, 5 groups per person; 70 percent private chunks, 22 percent shared with 1 to 4 people and a group, 3 percent group only, 5 percent organisation-wide. A person sees about 146 chunks of their own (0.015 percent) or about 52,000 with the organisation-wide part (5 percent).
- Method: one connection, prepared parameters, 20 warm-up and 200 timed queries with random users and terms, client-side time including the round trip on localhost.
- Titles: a separate table of 300,000 synthetic titles with trigram, prefix `tsvector` and ACL GIN.

Sizes at 1M chunks: heap 1,332 MB plus TOAST 1,598 MB (text, `tsv`, `vector(384)`), `tsv` GIN 216 MB, primary key 22 MB, ACL GIN 12 MB, HNSW `vector(384)` (m=16, ef_construction=64) 1,953 MB, built in 351 s with three workers under load; partial HNSW on the 5 percent organisation-wide part 97 MB. On a 200k subset: HNSW `vector` 391 MB, `halfvec` 223 MB, bit-quantised 66 MB.

### 6.2 Results (milliseconds, p50 / p95 / p99)

Vectors with the permission filter (top 10, 384 dimensions, 1M chunks):

| Case | p50 | p95 | p99 | Note |
| --- | --- | --- | --- | --- |
| Broad scope (52k visible, 5 percent), iterative scan `relaxed_order`, ef 100 | 6.2 | 13.4 | 17.5 | recall@10 against exact: **0.90** (ef 40: 0.87, ef 200: 0.93 at 7.2 / 14.3 / 18.1) |
| Same, `strict_order`, ef 100 | 6.0 | 85 | 107 | recall 0.87: slower tail, no better |
| Same with iterative scan **off** (pgvector 0.6 behaviour) | 3.6 | 7.9 | 12 | returns **2.1 rows of 10**: broken |
| Personal scope (146 visible), planner | 2.5 | 7.3 | 8.7 | the planner chose GIN then exact distance: recall **1.00** [V `EXPLAIN`] |
| "ACL first, then exact" forced over the 52k rows | 599 | 752 | 775 | never do this for broad scopes |
| Scope = 5 containers (0.05 percent) | 38.8 | 55 | 109 | mid-selectivity valley |
| Scope = 50 containers (0.5 percent) | 86 | 127 | 146 | worst case measured |
| Scope = 150 containers (1.5 percent) | 27.5 | 52 | 63 | |
| Scope = 500 containers (5 percent) | 7.7 | 14.2 | 17.0 | |
| Org-wide lane: partial HNSW, no filter, top 50 | 4.9 | 12.7 | 13.8 | the broad case is cheapest as its own index |
| Personal and group lane, top 50 (about 3,000 rows exact) | 43.8 | 67 | 91 | scattered heap pages; fix below |

Reading: pgvector chooses well at both ends (tiny scope: exact; broad: HNSW with iterative scan). **The valley between 0.05 and 2 percent selectivity costs 30 to 90 ms** because the exact path touches thousands of scattered heap pages and the graph walk must skip many rows. Mitigations, in order: keep the organisation-wide part in its own partial HNSW (no filter, 5 ms); store vectors as `halfvec` (half the pages); give the database more `shared_buffers` (the test ran at 128 MB); cluster `chunk` by first locator so one person's chunks are neighbours (not measured, [A]). Target for hybrid is set with this valley in mind (7).

Quantisation (200k subset, unfiltered top 10, recall against exact): `vector` HNSW 0.999 at 4.2 / 6.8 / 10.6; `halfvec` HNSW **0.998** at 3.2 / 5.4 / 6.8 with 43 percent smaller index; 1-bit HNSW with exact rerank of 100 candidates 0.998 at 4.0 / 11.9 / 18.3 with an index 6 times smaller. Decision: `halfvec` from the start; the bit index plus rerank is the lever for 50M.

Words and titles:

| Case | p50 | p95 | p99 |
| --- | --- | --- | --- |
| Words, 1 mid-frequency term, full scope, uncapped | 16.1 | 41 | 259 |
| Words, 2 terms (AND) | 12.1 | 18.5 | 24 |
| Words, 1 very common term, uncapped | 12.3 | **529** | **1,008** |
| Words, very common term, **capped at 2,000 candidates** | 1.0 | 86 | 100 |
| Words, mid term, capped | 11.4 | 25.7 | 51.7 |
| Words, 2 mid terms, capped | 6.7 | 13.2 | 16.2 |
| Words, personal scope | 1.8 | 10.2 | 25.9 |
| Mid term plus `ts_headline` snippets for the top 20 | 16.8 | 42.8 | 264 |
| Titles (300k): prefix `abc:*` with ACL | 3.2 | 7.6 | 8.8 |
| Titles: substring through trigram GIN | 3.9 | 9.4 | 10.6 |
| Titles: typo tolerant (`word_similarity`, transposed letters) | 8.6 | 25.6 | 43.8 |
| Titles: typo tolerant, personal scope | 2.4 | 8.0 | 9.7 |

Hybrid: RRF in one SQL (words capped at 1,000 then top 50, kNN top 50): full scope **77 / 100 / 126**, personal scope 5.5 / 18 / 35. Parts alone: kNN limit 10 7.4 / 15.5 / 20, kNN limit 50 58 / 83 / 118, words top 50 19 / 34 / 84. Taking only the top 20 from the vector lane, and running lanes in parallel (5), brings broad-scope hybrid to roughly the slowest lane, about 30 to 60 ms [A, derived, not measured as one].

Concurrency (mixed load: 40 percent title prefix, 30 percent words, 30 percent kNN; 4 shared cores at load average 17 to 22): 4 clients 238 queries/s (p50 13, p95 41 ms), 8 clients 346 queries/s (p50 18.5, p95 54), 16 clients 397 queries/s (p50 33, p95 96, p99 132). Order of magnitude: a single 4-core node serves several hundred searches per second; 10,000 users at one search per user per ten seconds is 1,000 per second at peak, hence read replicas (10) [A].

Writes (row with text, `tsv`, vector and two HNSW indexes): single-row insert 3.6 ms; 2,000-row `COPY` 25.8 s (13 ms per row; this test reinserted copies of existing vectors, which is the unfavourable case for HNSW); delete of 2,200 chunks 25 ms; ACL change 4 ms per chunk (4.2). Consequences: bulk backfill drops and rebuilds the HNSW indexes (351 s per million here) instead of inserting; steady state is a few hundred chunks per second per writer.

### 6.3 Embedding throughput on this CPU [V] (ONNX Runtime 1.32, Python `tokenizers`, chunks of about 700 characters, 156 to 218 tokens on average, batches of 16 sorted by length, load average 3 to 10)

| Model | Threads | Chunks/s | Tokens/s | Query of 4 to 5 tokens, p50 |
| --- | --- | --- | --- | --- |
| granite-97m-r2, float32 | 1 | 7.8 | 1,411 | 14.3 ms |
| granite-97m-r2, shipped `quint8_avx2` | 1 | 7.6 | 1,383 | 9.1 ms |
| granite-97m-r2, **dynamic INT8 quantised by me** | 1 | **16.5** | 2,983 | **2.7 ms** |
| granite-97m-r2, same | 4 | 34 | 6,151 | 3.5 ms |
| multilingual-e5-small, float32 | 1 | 9.5 | 1,478 | 14.1 ms |
| multilingual-e5-small, shipped `qint8_avx512_vnni` | 1 | 15.8 | 2,466 | 3.1 ms |
| multilingual-e5-small, same | 4 | 60 | 9,391 | 3.0 ms |
| granite-311m-r2, shipped `quint8_avx2` | 1 | 2.3 | 455 | 25.9 ms |

Reading: a query is embedded in about 3 ms with INT8, so interactive semantic search is affordable on CPU. Bulk embedding is the cost: at 16.5 chunks/s per core, **1M chunks need about 17 core-hours** (about 4 to 8 hours on four cores that are not shared), and 50M need about 35 core-days. The shipped `quint8_avx2` file gained nothing on this CPU; the INT8 I made myself did, because it uses the VNNI kernels. INT8 is lossy: cosine against float32 was 0.93 to 0.97 on six texts with mean pooling and 0.96 to 0.97 with CLS pooling [V, tiny sample]; this must be evaluated on retrieval quality (NDCG on our own German and English set) before INT8 is chosen, and **one index must never mix quantised and unquantised vectors**. Sanity: in a six-document micro set (German and English), all five queries, including German questions against English documents and the reverse, returned a correct document first with granite-97m in float32 and INT8. This is not a quality benchmark.

## 7. Targets for `docs/quality-targets.toml`

Hardware as in that file (4 cores, 2 GB for the server container) plus PostgreSQL beside it, 1M chunks, release build, warm cache, measured by an xtask-repeatable benchmark that generates its own corpus (same method as 6.1, no personal data):

```toml
[search]
instant_titles_p95_ms = 40
words_p95_ms = 100
hybrid_p95_ms = 200
query_embedding_p95_ms = 15
vector_recall_at_10_min = 0.9
text_searchable_after_write_p95_seconds = 5
vector_searchable_after_write_p95_seconds = 300
revoked_access_hidden_after_ms = 0
permission_leaks = 0
chunks_in_benchmark = 1000000
```

They are derived from 6.2 with headroom for the machine being a busy VM (measured p95: titles 8 to 26 ms, words capped 26 ms, hybrid 100 ms, query embedding 4.5 ms). `revoked_access_hidden_after_ms = 0` means "in the next request" and is proven by the verification test (4.5, test 3), not by timing.

## 8. Embeddings: models and runtime

### 8.1 Models (late 2026)

Sources: Hugging Face model API and model cards read today (licence, size, ONNX files), the Granite R2 card, the EmbeddingGemma card, the Qwen3-Embedding card; scores are the vendors' own and use different benchmarks and aggregations, so they are not comparable with each other.

| Model | Licence | Params | Dims (Matryoshka) | Context | Score as published | ONNX / CPU notes |
| --- | --- | --- | --- | --- | --- | --- |
| **granite-embedding-97m-multilingual-r2** (IBM, 2026) | Apache-2.0 | 97M | 384 | 32k | MTEB multilingual retrieval (18 tasks) **60.3**; avg of 5 retrieval benchmarks 52.2 | ONNX included; 52 languages with enhanced support incl. German; measured 16.5 chunks/s/core INT8 |
| granite-embedding-311m-multilingual-r2 | Apache-2.0 | 311M | 768 (512, 384, 256, 128) | 32k | MTEB multilingual retrieval **65.2**; truncated to 384: 63.8 | ONNX included; 2.3 chunks/s/core measured |
| multilingual-e5-small / base (Microsoft) | MIT | 118M / 278M | 384 / 768 | 512 | older generation; the R2 card reports that its predecessor of the same class (granite 278M R1) scores 52.2 | VNNI INT8 file shipped; 15.8 chunks/s/core measured for small; needs `query:` and `passage:` prefixes |
| Qwen3-Embedding-0.6B | Apache-2.0 | 596M | up to 1024, 32 to 1024 (MRL) | 32k | MTEB multilingual mean (task) **64.33**, English v2 70.70 | instruction-aware; heavy for CPU (about 6 times the 97M model), a GPU or fast CPU option |
| EmbeddingGemma-300m (Google) | **Gemma terms** (not OSI; login to accept; use restrictions and pass-on duties, I did not read the terms) | 303M | 768 (512, 256, 128) | 2k | MTEB multilingual v2 **61.15**, English v2 69.67; Q4/Q8 QAT variants | not default because of the licence; can be offered as an admin choice |
| BGE-M3 (BAAI) | MIT | 568M | 1024, dense plus sparse plus multi-vector | 8k | strong multilingual retrieval [A, not re-read] | ONNX exists; 6 times the cost of 97M |
| snowflake-arctic-embed-l-v2.0 | Apache-2.0 | 568M | 1024 (MRL) [A] | 8k [A] | [A] | ONNX int8 and q4 files exist [V file list] |
| nomic-embed-text-v2-moe | Apache-2.0 | 475M total [V] | 768 (MRL) [A] | 512 [A] | [A] | mixture of experts, no ONNX file in the repo [V] |
| jina-embeddings-v3 and v5 (text-small, nano) | **CC-BY-NC-4.0** [V] | 572M, 596M, 212M | | | | **excluded**: non-commercial |
| microsoft/harrier-oss-v1-0.6b, perplexity pplx-embed-v1-0.6b | MIT [V licence field] | 596M | | | newer (Mar and Jun 2026) [V dates]; an AACL 2026 audit says a Harrier model is in the global top half but collapses on some languages [V search summary] | not evaluated; candidates for the evaluation set |

**Decision**: default `granite-embedding-97m-multilingual-r2`: Apache-2.0, 97M parameters, native 384 dimensions (no truncation loss, small index), explicit German training, 32k context (we chunk at about 200 tokens anyway), ONNX released by the vendor, fastest per core in my measurement with INT8. Upgrade path for sites with spare CPU or a GPU: `granite-embedding-311m-multilingual-r2` with Matryoshka truncation to 384 (the card shows 63.8 against 65.2 at 768), same column shape, a re-embedding job. EmbeddingGemma and Qwen3 stay available as admin choices (the table of models is data, not code). Not done yet: one **quality evaluation**, a German and English query set against our own chunk types (which we generate, no personal data), NDCG@10 per candidate, float32 against INT8.

Vector storage: `halfvec(384)` (recall 0.998 against float32 on the subset), cosine distance, vectors normalised. Quantisation levers: INT8 model weights (6.3); `halfvec` index (6.2); 1-bit index plus float rerank for 50M.

### 8.2 Runtime and where it runs

| Option | Facts | Verdict |
| --- | --- | --- |
| `ort` 2.0.0-rc.15 (ONNX Runtime bindings), MIT or Apache-2.0, 31M downloads [V crates.io] | still a release candidate; links the native `libonnxruntime` (VNNI INT8 kernels, which I measured) | **use**, isolated in the `embed` container |
| `fastembed` 7.8.2, Apache-2.0 [V] | wraps `ort` and `tokenizers`, offers a model list; our model must be added by hand anyway | use only if it saves code; read its source first (framework rule 2) |
| `candle` 0.11.1 [V] | pure Rust, no native library, but no INT8 VNNI path for BERT-style encoders [A]; would be 2 times slower here | rejected for bulk work |
| Admin-configured OpenAI-compatible endpoint | zero local cost, no CPU needed | allowed, **default off** |

- **`embed` service**: `crates/embed` is a client for any OpenAI-compatible endpoint and, with the feature `onnx`, the `acloud-embed` service on `fastembed` (`deploy/embed.md`, `deploy/compose.embed.yml`). The server falls back to words and titles when it is down.
- Models are baked into the image or mounted; nothing is downloaded at run time; no telemetry.
- **Privacy of the remote endpoint**: enabling it sends the text of the indexed chunks to a third party. It needs a deliberate confirmation, what apps store stays excluded unless listed, and it is audited. A local server (llama.cpp, Ollama, vLLM) is the privacy-preserving use of the same setting.

## 9. What is built

| Part | Where | Notes |
| --- | --- | --- |
| Tables, configurations, outbox, triggers | `crates/core/migrations/0510_search_index.sql`, `0754_search_triggers.sql`, `0755_search_mail_chat_triggers.sql` | Text search configurations `search_german`, `search_english` and `search_simple` with `unaccent`. |
| Vector tables | `0511_search_vectors.sql` | `halfvec(384)` with HNSW only when pgvector 0.8 or later is available; otherwise the vector lane stays off. |
| Outbox | `crates/search/src/outbox.rs` | Written inside the domain transaction through triggers, so DAV, web and any later writer are covered. Coalescing, claim with `FOR UPDATE SKIP LOCKED`, backoff, dead letters after 10 tries (a new change of the same thing gives them their tries again), stale claims released after 5 minutes. |
| Indexers | `crates/core/src/sources/files.rs`, `crates/search/src/work.rs` | Re-read the domain state when they run. Files index the name at once and the content in the slow lane, once per blob hash. |
| Plugin entries | the plugins' `search` service | `docs/platform-2/services.md`; indexed through plugin work. |
| Query path | `crates/search/src`: `find.rs`, `lanes.rs`, `fuse.rs`, `judge.rs`, `page.rs`, `operators.rs` | Locator pre-filter, lanes in parallel with timeouts, RRF with k = 60, verification, snippets after verification. |
| Extraction | `crates/extract` | Sandboxed child `acloud-extract` for PDF, DOCX, XLSX and PPTX; plain text, code and data files are read in `crates/core/src/sources/words.rs`, where the trait `Reader` says who reads which kind of file. No OCR. |
| Embeddings and reranker | `crates/search/src`: `meaning.rs`, `vectors.rs`, `rerank.rs`; `crates/embed` | Off by default. The reranker reorders the top 30 verified hits of a full search within 1.5 s and follows the same confirmation as embeddings. |
| Worker and backfill | `acloud search:work`, `acloud search:backfill`, Admin, Search | `serve` runs the same work as a tick. Backfill queues in batches of 1,000 and waits above 5,000 pending jobs. |
| API | `crates/api/routes.toml` | `GET /search`, `GET /search/instant`, `GET /search/full`, page `GET /search/results`. |
| Benchmark | `cargo xtask search-bench [--chunks N]` | Generated corpus, enforces the `[search]` targets of `docs/quality-targets.toml` once the corpus is large enough. 100,000 chunks, release build: instant titles p95 19 ms, words p95 37 ms. |

Operators: `von:`, `an:`, `typ:`, `in:`, `vor:`, `nach:`, `am:`, date words in German and English, `"phrase"`, `-word`. Operators only narrow the result.

The vector tests in `crates/core/tests/search/vectors.rs` need pgvector 0.8. Without it they say NOT RUN, and in CI they fail.

Not built: answering questions from the hits.

## 10. Scale-out path [A, extrapolated from 6]

1M chunks: 2.9 GB table with TOAST, 0.22 GB words, 2.0 GB HNSW as `vector` (about 1.1 GB as `halfvec`, 6.2). 50M chunks, linearly: about 250 GB with `vector`, about 175 GB with `halfvec` (56 GB HNSW, 38 GB vectors, 100 GB text and words), and the hot part (HNSW plus vectors) wants 64 to 128 GB RAM on one node. Steps, each only when the previous one is measured insufficient:

1. `halfvec`, partial HNSW for the organisation-wide part, `shared_buffers` at a quarter of RAM, 1-bit index plus float rerank (index 6 times smaller).
2. Search on a streaming read replica; verification (4.4) always on the primary so replica lag can only miss new content, never show revoked content.
3. Hash partitioning of `chunk` and `chunk_vec` by first locator, fan-out of the lanes over partitions, merge in Rust (the lanes are already merged in Rust).
4. Embedding capacity: more `embed` containers (the work is embarrassingly parallel; 35 core-days for 50M), or the remote endpoint, or a GPU.
5. Only then an external engine behind a trait; the contract (locators in, verified ids out) does not change.

## 11. Owner decisions (2026-12-16)

1. Meaning search is off by default. The admin switches on the local `embed` container.
2. Remote embeddings need an explicit admin confirmation. What apps store, such as mail and chat, stays excluded by default.
3. `deploy` requires pgvector 0.8 or later.
4. PDF and Office text extraction lives in `crates/extract`.
5. No extension beyond the default. BM25 extensions are evaluated only if quality is insufficient.
6. EmbeddingGemma is not offered.

Tantivy, Meilisearch and Typesense were not installed or measured. Embedding quality was not measured. The 50M figures are linear extrapolation.
