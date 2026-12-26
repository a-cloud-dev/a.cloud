# web: dependencies for 0.7, then parts of words

Order of 26 December, 07:30 UTC. Branch `platform2/release-audit`, cut from `main` e25792c6; it holds only this report. `e847105a` is pushed as `platform2/s3-pieces`.

**1. Dependencies: nothing endangers an installation, and no hit is mended by a patch version, so no lock file changed.** cargo-deny 0.22.3, RustSec list of 24 December; pnpm 10.6.3.
- **a.cloud:** `cargo deny check` green for the main lock file and both of test guests. `pnpm audit --prod`: none. `mailcraft` (git) and `vendor/nkeys` are skipped by the check; looked up by hand by name, no entry.
- **happy-dom 20.0.11, only our web tests:** GHSA-w4gp-fjgq-3q4g, GHSA-6q6h-j7hj-3r64, GHSA-834v-8h66-3h79, GHSA-c8p4-j97h-3vg8 (high), GHSA-5fpq-26gf-qwcr (moderate). Not in the image; the tests read only our own HTML. Smallest update for all five: 21.0.4, a major version.
- **SDK, `acloud-cli`:** RUSTSEC-2026-0620, curve25519-dalek 4.1.3. Not reached: needs a nightly compiler and AVX-512, and we multiply only with our own key. Smallest update: ed25519-dalek 3 (curve25519-dalek 5.1.0), as `main` has. `pnpm audit` in `ui`: none. Licences pass under our `deny.toml`; the SDK has none of its own.
- **Hidden by our settings:** RUSTSEC-2025-0057, `fxhash` is no longer maintained. Only in `acloud-embed`, through fastembed and tokenizers; no fault known, no safe update. Seen only with `unmaintained = "all"`.
- **Outside both checks:** pgvector 0.8.1 in `deploy/Dockerfile.db`, [CVE-2026-3172](https://nvd.nist.gov/vuln/detail/CVE-2026-3172), mended in 0.8.2. Needs an account in the database and a parallel index build; our migration builds the index on an empty table. Existing databases also need `ALTER EXTENSION vector UPDATE`.
- **Did not run:** any scan of the base images (Debian, Alpine, PostgreSQL).

**2. Parts of words: design, no code.** Names of files already find parts of words; the text inside files does not. Measured on 100,000 generated texts (66 MB, 60 % German, 587,000 words, long tail), PostgreSQL 17, 4 cores, `fsync` off. Median ms; "all" is a person who may see everything, "one" sees 500 texts.

| | found: Wasser / Getriebe | size | write one text | log per text | search one | search all |
| --- | --- | --- | --- | --- | --- | --- |
| now | 17,379 / 3,152 | 220 MB | 0.40 | 2.9 KB | 0.3 to 5.0 | 0.2 to 20 |
| A `pg_trgm` on the text | 40,109 / 9,690 (all) | +72 to 78 MB | 0.53 | 22 KB | 0.5 to 9.8 | 0.4 to 108 |
| B every word ending in the full text search | 40,109 / 9,690 (all) | +422 MB | 0.89 | 87 KB | 0.4 to 11 | 0.3 to 25 |
| C list of all words, at most 200 per search | 24,169 / 4,531 | +59 MB | 1.11 | 13 KB | 0.4 to 320 | mostly over 8 s |

**Recommendation:** take A, one index on `lower(body)` and one more condition, because it finds everything, costs a third more space and no second copy of the text. Ask for parts only from three letters on and only when whole words gave fewer than ten hits, as the names do today, so the slow case (108 ms) stays rare. C is out (it misses hits and is slow), and B is the way back if a large installation finds A too slow.
**Limits:** the texts are generated, real ones have other frequencies; one search at a time; a hit inside another word also counts ("Rad" in "Grad"). Dictionaries for compounds were not measured: they need files on the database server.

**Questions, with what I do without an answer:** happy-dom 21, ed25519-dalek 3 in the SDK and pgvector 0.8.2: after 0.7? (I change none of them.) Shall `deny.toml` show unmaintained packages of others? (It stays.)
