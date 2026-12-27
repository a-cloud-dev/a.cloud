# web: state of the work

Branch `platform2/after-release-web`, 27 December, merged with bc0d820d. Newest on top. What is on main already is left out here, git has it.

## 00. sso: both steps are pushed, **please do not merge yet**

The server tests for them have **not run**: building them would replace the server the browser suites are using. Step 1 (67ae1ed8) went out earlier than I wanted, together with a status commit.

- Step 1, 67ae1ed8: `ssrf.rs` and its exception are away, sign-in, `ai` and the store's client come from `acloud_outbound`. Clippy clean.
- Step 2, b3bef482: `crates/sso`. Its own tests: 10 passed, 3 did not run (they need Keycloak). Clippy clean. `verify`: 27 of 28, `boundaries` is red until your rows are there: `crates/sso` may depend on `base`, `outbound`, `people`; `server` also on `sso`.

## 0. The kit parts of the calendar, first results (the whole run on 47e947db is going on)

Run on 7df22203 with main 79251762a, both suites whole, server built from the same state.

| Suite | Result |
| --- | --- |
| Main interface, Chromium and Firefox | 132 and 138 passed; red: see below |
| App pages, Chromium, Firefox, WebKit | 143 passed; 142 and 1 skipped; 142 and 1 skipped |

1. **A fault of the branch on 7df22203, already mended on 47e947db:** `elements.spec` "calendar has no findings", light and dark, both browsers (`label-content-name-mismatch`). **The cause I wrote here first (`EntryBlock`) was wrong.** It was `MonthGrid`: an entry showed "9 AM" and its name said "9:00 AM". On 47e947db `elements.spec` is green in Chromium, and the main interface there has 150 of 150. If a short entry of the week has the same trouble I measure next; no test looks at the week.
2. **Red on main, not of the branch, mended here in ecab25e2:** `earlier-edition` and `surface-sign-in`. `server/tests/component_http/surface.rs` read `Acloud_E2E_REGISTRY` instead of `ACLOUD_E2E_REGISTRY` since bd193058 (a replace over names). With it both are green in Firefox.
3. **I must correct myself:** my "140 passed" on c791971b hid number 2. The suite builds these packages with `cargo test` from the checkout it is started in, and that was an older one with the right names. From now on it runs from the state it judges.
4. **A jump:** what stands below a calendar moves down by 292 px when the calendar is loaded late (900 px high window). The place kept free is `h-96`, the calendar is higher. A calendar alone on its page moves nothing. If main does the same I say after the run; the kept height was the same there.
5. **Chat itself is not in this repository, so it did not run.** A stand-in of mine (week, card, moving, drawing, month and day) behaves in all three browsers on 9a20eef4: the card stands beside the entry, Escape closes it and gives the focus back.

## 1. For main: 92ec44ac (b67fa395 with bc0d820d merged), an upload that only trickles

It was simple. A body that sends less than 1 KB a second over twice `SERVER_IDLE_TIMEOUT` (150 seconds) is ended with 408 and gives its place back. Only the time in which the server waits for bytes counts, so a slow disk or S3 of ours ends nobody. It raises the price of holding places, it does not make it impossible: who sends 1 KB a second still keeps one.

| Ran on 92ec44ac | Result |
| --- | --- |
| `a_body_that_only_trickles_is_ended`, seen red first; `a_body_on_a_slow_line_arrives_whole` | green |
| Server tests by name: idle, stall, uploads, S3, mail, sign-in, chunks, single sign-on, redirects | 109 passed, 19 ignored |
| Clippy of the server; `verify` | clean; 28 of 28 |

**Not run:** the whole suites, browsers, IPv6 tests, a real S3.

## 2. The weight of the pages (findings, nothing changed)

Optimised server of cf6524aa, Chromium, processor four times slower, "Fast 4G" (165 ms, 8.1 Mbit/s), median of 5. KB as sent. First visit / second visit. "Seen" is the largest piece of content. "Work" is the main thread in all, "blocked" the part in tasks over 50 ms.

| Page | Requests | KB | JS KB | Seen ms | Usable ms | Work ms | Blocked ms |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Start | 38 / 10 | 498 / 17 | 411 / 0 | 1660 / 928 | 1689 / 805 | 730 / 695 | 181 / 179 |
| Files | 30 / 3 | 502 / 7 | 429 / 0 | 1616 / 900 | 1796 / 1068 | 1023 / 894 | 431 / 392 |
| Folder of 1,200 (*) | 30 / 3 | 507 / 12 | 429 / 0 | 1696 / 1064 | 1934 / 1282 | 1135 / 1113 | 529 / 574 |
| Settings | 31 / 3 | 489 / 7 | 418 / 0 | 1524 / 868 | 1770 / 913 | 883 / 820 | 346 / 324 |
| App Store | 32 / 3 | 504 / 7 | 430 / 0 | 1420 / 760 | 1716 / 804 | 757 / 715 | 232 / 222 |
| App page (**) | 36 / 6 | 680 / 11 | 598 / 0 | 1396 / 740 | 2740 / 1618 | 1050 / 877 | 263 / 224 |
| Sign-in | 24 / 1 | 446 / 3 | 378 / 0 | 1328 / 732 | 1665 / 773 | 639 / 590 | 213 / 212 |

(*) Before the mend of a941; measured again once that is on main. (**) Our probe app, which uses every part, so also the text editor. An app without `RichText` does not load that.

**No page keeps the limit of 300 KB of JavaScript.** Of the script loaded, 30 to 38% runs. The rest of a first visit: font 48 KB, CSS 16 KB.

Script by package on Files, KB: react-dom 54, `remote/host` (parts of apps) 40, Inertia 30, `features/files` 22, lucide 21, `features/shell` 16, English texts 14, `ui/kit` 12, `tanstack/virtual-core` 11, `ui/ribbon` 11, `@a-cloud/ui` 10, tailwind-merge 9, sonner 6, es-toolkit 6. The sign-in has nearly the same list, without the files and the shell. The app page adds ProseMirror and our editor, 127 in one piece.

Largest pieces, KB, with the part of them that runs:

| Piece | KB | Runs | Pulled in by | Not needed on |
| --- | --- | --- | --- | --- |
| `app` | 142 | 15 to 22% | `app.tsx` takes `WindowHost` and `signInEnded`, `SuiteLayout` the navigation and windows of apps: together all parts of apps, ribbon, board, table | every page but apps |
| `RichText` | 127 | 10% | `richtext.tsx`, only if the app names it | apps that only show text |
| react | 57 | 29 to 35% | all | - |
| inertia | 39 | 23 to 35% | all; precognition 3 of it | - |
| `FilesBrowser` | 21 | 51% | Files | - |
| `light` of the store | 19 | 28% | store: servers, keys and settings of apps at once | the store of a normal user |
| `dist` (Radix, floating-ui) | 17 | 23% | every menu | sign-in |
| `PageMain` | 15 | 60% | the shell | - |
| `pluginIcons` | 14 | 92% | a table of all icons for apps | sign-in |
| texts | 14 | 100% | all texts of the interface at once | most of it on each page |

Ranked by gain. "Tried" means built in a copy and weighed, so the number is measured, not guessed:

| # | What | Gain | How sure |
| --- | --- | --- | --- |
| 1 | Load the parts of apps only when an app or one of its windows is open | Files 429 to 352 KB, start 411 to 306, Settings 418 to 316, store 430 to 334, **sign-in 378 to 215**. Sign-in usable 1656 to 1242 ms. Blocked 25 to 55% less on both visits | tried, two runs of 4 rounds each, in turns with today's build. In Settings and the store the largest content came about 170 and 220 ms later, that needs a look |
| 2 | App page: start editor and sandbox page together with the bundle, today they come one after another | up to about 350 ms | read from the timeline |
| 3 | An editor for showing text only, apart from the one for writing | up to 100 KB on such apps | guess |
| 4 | Table (`virtual-core`) only from a length that needs it | 12 KB on Files | tried |
| 5 | Texts by area instead of all at once | about 8 KB | guess |
| 6 | tailwind-merge replaced by classes that do not collide | 7 to 8 KB | tried; much work |
| 7 | Precognition only where a form uses it | 3 KB | tried |
| 8 | Start page: pictures under "Continue" without `v`, so the browser asks for all of them on every visit; with it they are kept for a year, as in Files | 4 requests | read in the source |
| 9 | `favicon.svg` and `store-icon.svg` have no `Cache-Control` | 2 requests | read |

- **A trap in 1:** only making these imports lazy makes it worse (start 411 to 468 KB), because both pieces are asked for at start anyway. The condition is what gains. The sessions of `signInEnded` need a small register apart from `session.ts`.
- **After 1,** start 306, Settings 316, store 334 and Files 352 are still above 300. The rest must come from 4 to 7 and from the shell.
- **Preloading the font** gave no gain in one run.
- **Asked twice or late:** every page asks for its own address a second time (deferred: news and badges, 1.8 KB), the start page once more with `tz`. The search palette (11 to 16 KB) comes after the start, on purpose.
- **Limits of this measurement:** the server speaks HTTP/1.1 here, six connections; behind a proxy with HTTP/2 the many small files cost less. Times differ by up to 15% between runs, bytes do not. No real phone, no Firefox, no WebKit.

**Question:** do I build number 1, with 8 and 9? Without an answer I leave it and go on with `sso`.

## 3. `sso`, the page before any code moves

**In one sentence:** `crates/sso` gets the protocol (what is in `server/src/identity/oidc`, 1,109 lines); accounts, links and tables stay in `people`.

**Public functions and their callers**

| Function of `Oidc` | Caller |
| --- | --- |
| `new(Policy)` | `server/src/identity/mod.rs` |
| `begin(provider, redirect_uri, link_user)` gives the address and `Pending` | `sso_logins`, `sso_links` |
| `complete(pending, provider, secret, query)` gives `Completed` | `sso_logins` |
| `verify_logout_token(provider, token)` | `sso_backchannel` |
| `end_session_url(provider, hint, return_to)` | `sessions` |
| `check_issuer`, `discover_issuer` | `admin_sso` |

- `map_claims` becomes `Completed::claims_for(provider)`, so no caller handles raw claims. `OidcError` stays with its codes.
- `verify_with`, `Rules`, `TokenError`, `with_key_cooldown` are used outside only by tests. The tests move with the code, so these become private or a `testing` feature. `verify_token` and `parse_quota` have no caller outside and become private.

**Tables:** none. `oidc_providers`, `identities` and `sso_memberships` stay with `people`: the first sign-in writes the account, its link and its groups in one transaction, and `users`, `groups` and `group_members` belong to `people`. Moving them would need a second writer or a split transaction.

**Stays in the server:** routes and handlers, session and cookies, `steps` (what is pending between two requests), `vault` (sealed secret and ID token), second factor, audit, the rate limits.

**Depends on:** `base` (random tokens, time), `people` (`Provider`, `SsoClaims`), `outbound`; and `jsonwebtoken`, `sha2`, `subtle`, `base64`, `url`, `serde`, which are all in the lock file. `reqwest` with its feature `form` for the token request, no new crate.

**The framework's client goes.** `policy.client` does all it does here: no redirects, no proxy, checked addresses, 10 and 5 seconds. Its body is read in pieces with the same bound of 1 MB. So `ssrf.rs` goes with its line in `dialers.rs`. Its two other users, `ai` and the client of the store, take `Policy::public()` or `chosen_by_an_administrator()` directly.

**Steps:** 1. `ssrf.rs` away, all on `policy.client`, in place. 2. The move, with its tests (`sso/tokens`, `sso/tokens_real`, `hardening/discovery`). 3. Rows for `crates/sso` in `AGENTS.md` and `xtask`: **yours**, I write the wish here. Until then `boundaries` is red.

**Questions, with what I do without an answer:** tables stay in `people` (yes). `Oidc` keeps its name (yes). I begin with step 1 only after your word.

Still waiting for your word from before: `pg_trgm` for parts of words.
