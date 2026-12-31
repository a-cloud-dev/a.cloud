# Search: one box for everything

One search over files and their content (text, PDF and Office documents), people and the entries that apps add. Meaning search is optional. The SQL of the search is in `crates/search`.

## Decisions

1. **PostgreSQL only.** `tsvector` (German and English) for words, `pg_trgm` for parts of words and typos, `pgvector` HNSW for meaning, fused by reciprocal rank. No second data store: nothing to keep in step, and backup and restore are the existing ones. Tantivy, Meilisearch and Typesense were not used, because each is a second copy of the data and of the permissions.
2. **Permissions are not stored in the index rows.** They are resolved at query time.
3. **Every hit is checked twice.** The index filters by place, then the owner of the data confirms the hit before a title or snippet is read. A stale index can miss results, never leak them.
4. **The framework's `search` feature is not used.** It searches one model at a time, returns keys only, filters on single values, and its database engine has no German stemming.
5. **Meaning search is off by default.** The administrator turns on the local `embed` service (`deploy/embed.md`) or an OpenAI-compatible endpoint. Sending text to an outside endpoint needs a confirmation. What apps store does not go to an outside endpoint unless the administrator lists it. The default model is `granite-embedding-97m-multilingual-r2` (Apache-2.0, 384 dimensions, German and English).
6. **Meaning search needs pgvector 0.8 or later.** Older versions return too few rows when a filter is applied. Without it only words and titles are searched.
7. **No extension beyond pgvector and those of PostgreSQL itself.** BM25 extensions are looked at only if quality is not enough.
8. EmbeddingGemma is not offered, because its licence is not an open one. Models under non-commercial licences are excluded.

## Permissions

- Title, path, snippet and author are read only for confirmed hits. The path begins at what the person can see: the own home, the shared folder, the team folder, or the folder of an agent's key. `in:` looks at that part and nothing above it. The text given to the embedding model holds title and words, never the path.
- Deleting, unsharing and removing a group member hide results at once: the check reads the live rights, and the index follows.
- Counts and facets come only from confirmed hits. At most 50 hits of a kind are checked, so counts are approximate.
- Each lane asks for candidates, drops those its source hides and, if places stayed empty, asks once more for ten times as many. A hit is missed when more than 1,100 hidden ones rank before it (550 for meaning). More words find it.
- Index rows carry **locators**, the places a thing lives in, such as the folders on the path of a file. The query carries what the person can reach now. So a share or a group change rewrites nothing in the index; only a move does. An access list on every row was measured and rejected: rewriting 10,000 rows took 40 seconds.
- Each kind has a `Source` (`crates/search/src/source.rs`; the sources are in `crates/core/src/sources`). `visible` returns the ids the person may see now. `sealed` names those whose text the person may not read: they are found by name only.
- The caller's `Ctx` counts: an agent with a key searches only the folders of its key and finds no entries of apps. What the network zone of the caller closes takes no part. A caller of MCP whose zone is not known counts as outside.
- A kind whose source fails gives no hits, and the answer names it.

| Kind | Place | Rules |
| --- | --- | --- |
| Files | the home and each folder above | what is in the trash is hidden at once, versions are not indexed, team folders follow their rights |
| People | the directory | everybody signed in; disabled and team accounts are left out; no meaning search |
| Entries of apps | one per entry | checked against the live rights; hidden where the zone rules forbid the app |

## A query

1. Operators are read: `von:`, `typ:`, `in:`, `vor:`, `nach:`, `am:` (or `from:`, `type:`, `before:`, `after:`, `on:`), date words in German and English, `"phrase"`, `-word`. An operator only narrows the result.
2. Lanes run in parallel: titles (prefix and typos), words of the content, and meaning.
3. The lanes are fused in Rust by reciprocal rank (k = 60; titles weigh 1.5, words and meaning 1).
4. The hits are confirmed, then snippets are made.
5. An optional reranker reorders the top 30 within 1.5 seconds.

While typing only titles are searched. A lane ends after 200 ms then, and after 400 ms in a full search. What was cut off is named in `late`; "Search longer" asks again with 5 seconds for each lane. A meaning hit counts only below a cosine distance of 0.85, so that a search never fills up with unrelated things. German compound words are not split.

The API is `GET /search`, `GET /search/instant`, `GET /search/full` and the page `GET /search/results`.

## The index

| Part | Where | Notes |
| --- | --- | --- |
| Tables and text configurations | `crates/core/migrations/0001_schema.sql` | `search_german`, `search_english`, `search_simple` with `unaccent`; `halfvec(384)` with HNSW when pgvector 0.8 is there |
| Outbox | `crates/search/src/outbox.rs` | written in the transaction of the change, so WebDAV and the web are covered; workers claim with `FOR UPDATE SKIP LOCKED`; given up after 10 tries until the thing changes again |
| Indexing | `crates/search/src/work.rs`, `crates/core/src/sources/files.rs` | reads the current state when it runs; the name of a file is indexed at once, its content later |
| Entries of apps | the `search` service of an app | `docs/platform-2/capabilities.md` |
| Text of documents | `crates/extract` | a sandboxed child for PDF, DOCX, XLSX and PPTX; text files are read in `crates/core/src/sources/words.rs`; no OCR |
| Workers | `acloud search:work`, `acloud search:backfill`, Administration, Search | `serve` runs the same work |

The targets are in `[search]` of `docs/quality-targets.toml`. `cargo xtask search-bench [--chunks N]` measures them on a generated corpus. The vector tests in `crates/core/tests/search/vectors.rs` need pgvector 0.8; without it they say NOT RUN, and in CI they fail.

Not built: answers to questions from the hits.

## If it grows

In this order, each step only when the one before is measured to be not enough: smaller vector indexes, search on a read replica with the check on the primary, partitions of the index, more `embed` containers, and only then an outside engine behind one trait. Tantivy on every server is rejected as a default.
