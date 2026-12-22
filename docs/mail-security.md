# Mail security: requirements and test catalogue

Brief for the SMTP and IMAP agents. Read `AGENTS.md`, `docs/mail.md` and this file. Every item has an id; a test names its id in its function name (`sm_01_...`) so `docs/feature-map.toml` can point at it. All tests run against a real PostgreSQL and real sockets on loopback, with generated mail only.

## 0. Sources and what could not be read

| Source | Revision | Used for |
| --- | --- | --- |
| `stalwartlabs/stalwart` v1.3.0 | `0457bd74453630e61a9ade49e5587e3aa889119c` | `CHANGELOG.md`, `SECURITY.md`, `resources/schema/schema_oss.json.gz` (configuration schema with defaults) |
| `stalwartlabs/stalwart` v0.15.5, v0.12.4, v0.11.8, v0.10.7, v0.9.4 | `9aecfc1d`, `4cf3dfc9`, `7dc62081`, `8fd983f2`, tag v0.9.4 | checked only for licence headers |
| `stalwartlabs/smtp-proto` | `f9c4edfbda406615ed70bfb073f7eb1e5a157197` | line limit, DATA terminator tests (Apache-2.0 OR MIT) |
| `stalwartlabs/mail-parser` | `4e3db76a4f31fd81ac145269d2199281ee870876` | MIME limits (Apache-2.0 OR MIT) |
| `stalwartlabs/mail-auth` | `ab46ac7fd3d74a3e26a3d9f16fcedb43d5acdc64` | SPF and ARC limits (Apache-2.0 OR MIT) |
| `stalwartlabs/mail-send` | `d67abf24bb2a0312fdb6976c53c671d833676dab` | client defaults (Apache-2.0 OR MIT) |
| GitHub advisories of Stalwart | read 2026-12-16 through the web page (the API was not reachable) | section 2 |

Important limit of this document: in v1.3.0 and in every older tag checked (0.9.4 to 0.15.5) **every `.rs` file of `crates/smtp`, `crates/imap`, `crates/imap-proto`, `crates/common` and `crates/smtp-proto` carries `AGPL-3.0-only OR LicenseRef-SEL`** in its SPDX header. By the licence rule none of them was opened. So the limits below do not come from session code but from (a) the shipped configuration schema defaults, which is data without a licence header, (b) the changelog, (c) the permissive crates. Where a value is only known from Stalwart's documentation or from reasoning, the table says "ours". The implementing agents must not look into those files either.

Stalwart's `SECURITY.md` supports 1.x and 0.16.x only; fixes land in the latest minor only. Its own parsers (`mail-parser`, `mail-auth`) were the source of two of its advisories (cyclic MIME, From parsing mismatch): pin versions, run the regression tests below against every upgrade, and fuzz.

## 1. Limits and defaults

"SW" is Stalwart's default from `schema_oss.json` `fields.<Object>.defaults`. "Ours" is what we set. We take the stricter value unless a real client needs more (reason given).

### 1.1 SMTP (smtp-in on port 25, submission on 587 and 465)

| Limit | SW default | Ours | Evidence |
| --- | --- | --- | --- |
| Command line length | not in schema | 4096 octets incl. CRLF; 998 in DATA is not enforced, see SM-30 | `smtp-proto` `request/receiver.rs` `MAX_LINE_LENGTH = 4096` |
| Address length (path) | n/a | 256 octets, domain 255 | `smtp-proto` `request/parser.rs` `MAX_ADDRESS_LEN`, `MAX_DOMAIN_LEN` |
| Max message size | 104857600 (100 MiB), `MtaStageData.maxMessageSize` | submission 50 MiB, smtp-in 50 MiB, configurable; `0` must not mean "reject all" and not "unlimited" (SW fixed that in 0.16.16: decide, test) | schema `MtaStageData` |
| Max recipients per message | 100, `MtaStageRcpt.maxRecipients` | 100 smtp-in, 100 submission | schema |
| Max messages per session | 10, `MtaStageData.maxMessages` | 10 smtp-in, 50 submission | schema |
| Failed RCPT before disconnect | 5, `MtaStageRcpt.maxFailures` | 5 | schema |
| Wait after failed RCPT | 5 s, `waitOnFail` | 5 s, real delay, test it | schema |
| Auth failures per session | 3, `MtaStageAuth.maxFailures` | 3 | schema |
| Wait after auth failure | 5 s | 5 s | schema |
| Idle timeout per command | 5 min, `MtaInboundSession.idleTimeout` | 5 min command, 3 min in DATA between reads, 30 s for the greeting phase before EHLO | schema |
| Max session duration | 10 min, `maxDuration` | 10 min smtp-in, 1 h submission | schema |
| Bytes per session | 262144000 (250 MiB), `transferLimit` | 250 MiB | schema |
| Received headers (loop) | 50, `maxReceivedHeaders` | 50, reject with 554 5.4.6 | schema |
| EHLO required | true | true | schema `MtaStageEhlo.require` |
| Reject non-FQDN EHLO | only on port 25 | only on port 25 | schema |
| AUTH required | `local_port != 25` | submission always, smtp-in never | schema `MtaStageAuth.require` |
| SASL offered | plain, login, oauthbearer, xoauth2 only when `local_port != 25 && is_tls` | same: never offered before TLS, never on port 25 | schema |
| Sender must match auth | true, sub-addresses `+tag` allowed since 1.2.3 | true | schema, changelog 1.2.3 |
| Relaying | only when `authenticated_as` is set | same | schema `allowRelaying` |
| VRFY, EXPN | off for anonymous, on for authenticated | off for everybody (`502 5.5.1`) | schema `MtaExtensions` |
| PIPELINING, CHUNKING, REQUIRETLS | on | PIPELINING on, CHUNKING on after SM-40..45 pass, REQUIRETLS off in step 1 | schema |
| DSN, DELIVERBY, FUTURERELEASE | only authenticated | off in step 1 | schema |
| Auto-ban (abuse = relay attempts or failed RCPT) | 35 per 24 h per source | 20 per 24 h, ban 1 h doubling | schema `Security.abuseBanRate` |
| Auto-ban (failed logins) | 100 per 24 h | 20 per 24 h | schema `authBanRate` |
| Auto-ban (loitering: connect and drop) | 150 per 24 h | 50 per 24 h | schema `loiterBanRate` |
| Ban key | IPv6 /64, not single address (1.2.0) | IPv4 /32, IPv6 /64 | changelog 1.2.0 |
| Max connections per listener | per listener, `NetworkListener.maxConnections` | smtp-in 200 total, 10 per IP; submission 100 total, 10 per account and per IP | schema |
| TLS handshake timeout | 60 s | 30 s | schema `NetworkListener.tlsTimeout` |
| Writes to a stalled client | time out (1.2.0) | 30 s per write | changelog 1.2.0 |

### 1.2 Outbound delivery and queue

| Limit | SW default | Ours | Evidence |
| --- | --- | --- | --- |
| Connect, greeting, EHLO, MAIL, RCPT timeout | 5 min each | 2 min each; DATA reply 10 min | schema `MtaConnectionStrategy` |
| Max time `mail-send` waits | 1 h default in the client crate | never use the default, set every timeout | `mail-send` `smtp/builder.rs` |
| Expire | 3 days or 5 attempts | 5 days | schema `MtaDeliveryExpirationTtl` |
| MX hosts tried | 5, multihomed 2 | 5, 2 | schema `MtaRouteMx` |
| STARTTLS, MTA-STS, DANE | optional, optional, optional; MTA-STS `testing` | step 2: DANE and MTA-STS enforced when published, opportunistic otherwise; MTA-STS `testing` only for own domains in the first week | schema `MtaTlsStrategy`, `MtaSts` |
| MTA-STS policy max age cache | 7 d | follow the policy, cap 1 year | schema |
| Relay to loopback or unspecified (also IPv4-mapped) | refused (1.2.4) | refused for MX results; allowed only for explicitly configured relay | changelog 1.2.4, 0.16.19 |
| Inbound DMARC/TLS-RPT/ARF report | 25 MiB, 100000 entries | 10 MiB, 10000 entries, parts bounded, off the async runtime | schema `ReportSettings`, advisories GHSA-7hw7, GHSA-6rmc, GHSA-xw2w |

### 1.3 MIME and parser

| Limit | Value | Evidence |
| --- | --- | --- |
| MIME nesting depth | `mail-parser` default 64; ours 20 (real mail rarely passes 10) | `mail-parser` `parser/mod.rs` `DEFAULT_MAX_DEPTH = 64` |
| MIME parts | 10000 default; ours 1000 | same, `DEFAULT_MAX_PARTS` |
| Encoded nesting (base64 inside base64 etc.) | 3 | `DEFAULT_MAX_ENCODED_NESTING` |
| Header fields | parser 65536; SW store 5000 `Email.maxHeaderCount`; ours 1000 | schema, parser |
| Header block size | parser 1 MiB; SW 524288; ours 256 KiB | schema `Email.maxHeaderSize` |
| Header values | parser 262144 | `DEFAULT_MAX_HEADER_VALUES` |
| Boundary needle | 128 octets | `parser/delimiter.rs` `MAX_NEEDLE` |
| Attachment | SW 50 MB | schema `Email.maxAttachmentSize` |
| ARC chain | more than 50 headers is `fail` (chain too long); ours 10 | `mail-auth` `arc/verify.rs` |
| SPF | 10 DNS-querying terms, 10 PTR names, domain 255, label 63 | `mail-auth` `spf/verify.rs` |

### 1.4 IMAP

| Limit | SW default | Ours | Evidence |
| --- | --- | --- | --- |
| Request size (all tokens, including empty `""` and `(`, counted at their in-memory size) | 52428800 (50 MiB) | 50 MiB for APPEND literal only; 64 KiB for everything else; before login 8 KiB | schema `Imap.maxRequestSize`, changelog 1.1.1, 0.13.4 |
| Single argument | raised to 8000 bytes in 0.16.0 | 8000 bytes for quoted and atom arguments | changelog 0.16.0, 0.13.3 |
| Non-synchronising literal over the limit | discarded (0.16.10) | discarded and connection closed, never buffered | changelog 0.16.10 |
| Messages per FETCH, SEARCH, STORE, MOVE, UID EXPUNGE | 1000000, `MESSAGELIMIT` | 100000 | schema `maxMessagesPerCommand` |
| Messages per COPY, APPEND | 1000000, `SAVELIMIT` | 10000 | schema |
| SEARCH nesting | 32 levels (1.0.3) | 32 | changelog 1.0.3 |
| Limits on FETCH items, SEARCH criteria, sequence set size, flags, header field names | exist since 1.2.0, values not published | ours: 64 FETCH items, 128 criteria, 1000 sequence ranges, 100 flags, flag length 128, 32 header names | changelog 1.2.0, schema `Email.maxFlagsPerEmail=100`, `maxFlagLength=128` |
| Mailbox name length, depth, count | 255, 10, 250 | 255, 10, 250 | schema `Email` |
| Unauthenticated timeout | 1 min | 1 min | schema `Imap.anonymousTimeout` |
| Authenticated idle timeout | 30 min | 30 min | schema `authenticatedTimeout` |
| IDLE timeout | 30 min | 29 min (RFC 3501 asks for at least 30 min of client re-issue; send the break before the 30 min NAT limits, test with a client that re-IDLEs) | schema `idleTimeout` |
| Auth failures per connection | 3 | 3, then `BYE` | schema `maxAuthFailures` |
| Concurrent authenticated connections per account | 16 | 16 | schema `maxConcurrentConnections` |
| Requests per account per minute | 2000 | 2000 | schema `Imap.rateLimit` |
| COMPRESS=DEFLATE | on, about 450 KB state per session | off until fuzzed | schema |
| AUTH over cleartext | refused unless `allowPlainTextAuth`; advertise `LOGINDISABLED` | always refused, no switch | changelog 0.16.22 |
| UIDBATCHES | min batch 500, max 10000 batches | not implemented | schema |

## 2. Findings from Stalwart: what went wrong, the test we write

Components: `smtp-in`, `submission`, `imap`, `parser`, `queue`, `auth`, `web-html`. "Version" is where Stalwart fixed it. Ids: SM smtp, SB submission, IM imap, PA parser, QU queue, AU auth, WH web-html.

### 2.1 Advisories (published)

- **IM-01** [imap, parser] CVE-2025-61600, 0.13.4, High. The IMAP command parser appended to a dynamic buffer in the argument and quoted-argument states without any limit; unauthenticated memory exhaustion. Test: given an unauthenticated connection, when the client sends 1 GiB of `a` in one atom, in one quoted string, and an endless `{n+}` literal, then the server closes the connection after at most the limit and process RSS stays under 64 MiB over the whole test (measure with the process in a cgroup or by reading `/proc/self/statm` in a test server started in-process).
- **IM-02** [imap, parser] CVE-2026-26312, 0.15.5, Medium. Malformed nested `message/rfc822` made `mail-parser` return cyclic part references; `FETCH BODYSTRUCTURE` looped and ate memory. Test: store a message whose nested `message/rfc822` parts point back to a parent boundary (corpus under `tests/data/mime/cycle-*.eml`, generated), `FETCH 1 BODYSTRUCTURE`, `BODY[1.1.1]`, `ENVELOPE` return within 1 s and the process memory is bounded; the body structure builder has its own depth counter independent of the parser.
- **PA-01** [parser, smtp-in] GHSA-38gc-j5wg-226f, 1.3.0, Moderate. The address parser and the DMARC author-domain selection read a malformed `From` differently (bare CR in the address; a comment or folded line in the domain next to a second address). The attacker's own domain passed SPF and DKIM and the message showed `dmarc=pass` for the victim's domain. Test: for each malformed `From` in the table in 6.4, given SPF pass for the envelope domain, when delivered, then either the message is rejected `550 5.7.1` or DMARC is evaluated on exactly the domain the web and IMAP envelope show; a test asserts that the same function produces both the DMARC domain and the displayed address.
- **SM-02** [smtp-in, parser] GHSA-7hw7-gq2q-796x and GHSA-6rmc-9q5j-vxj3, 1.2.3/1.2.4, High. Unauthenticated inbound DMARC, TLS-RPT and ARF reports were parsed and indexed without bounds (decompression, zip directories, words indexed). Test: send a 20 KiB zip bomb (1 GiB expansion), a zip with 100000 entries, a report with 1 million records; the message is accepted or refused, the SMTP session of other clients keeps its latency (p99 under 100 ms measured concurrently) and memory stays bounded; parsing runs on a blocking pool with a deadline.
- **SM-03** [smtp-in] GHSA-xw2w-jwmw-v6g9, High. Unlimited report attachments per message stalled inbound SMTP. Test: a report mail with 5000 attachments is cut at a small fixed number of parts.
- **PA-02** [parser] GHSA-3v65-6jq9-v3hw, High. A crafted PDF attachment exhausted memory in text extraction for search. Test: a generated PDF with a huge object stream and a deeply nested page tree is indexed in a child process with an address-space limit and a time limit; failure marks the message "not indexed" and nothing else. Same rule for any text extractor, thumbnailer (`crates/render` already runs sandboxed).
- **QU-01** [queue, smtp-in] GHSA-ggp6-9qpj-58hf, Moderate. CR/LF in a Sieve `redirect` address injected SMTP commands in outbound delivery. Test: any address stored for delivery (rule redirect, forward, alias, identity, vacation reply-to) containing `\r`, `\n`, NUL or other control characters is refused when saved and again by the delivery engine when it builds `RCPT TO`; a unit test feeds hostile addresses into the SMTP client and asserts no extra command is written.
- **SB-01** [submission, imap] "Mailbox sharee with the share right can grant rights it does not hold" (GHSA-ghcg-xp2h-7pw4, fixed 1.3.0 for JMAP and IMAP `SETACL`). Test: user B holds `a` on A's mailbox but not `d`; `SETACL` granting `d` to C returns `NO`.
- Not mail-relevant for us but note: CalDAV expansion (CVE-2025-59045) and multiget repetition (GHSA-hf56) are the same class as IM-01: unbounded work from small input. Our DAV crate has its own tests; see the generic rule R-1 in section 8.

### 2.2 Changelog fixes, security

- **IM-03** [imap, auth] 1.2.2: STARTTLS was accepted after login. Test: after `LOGIN`, `STARTTLS` returns tagged `BAD`; `CAPABILITY` after login no longer lists `STARTTLS`.
- **IM-04** [imap] 0.16.22: commands received before `STARTTLS` stayed buffered and ran after the handshake (CVE-2011-0411 class). Test: see SM-20 and IM-20.
- **SM-04** [smtp-in] 0.16.22: SMTP state (EHLO name, MAIL FROM, RCPT list, AUTH) obtained before STARTTLS survived the handshake. Test: `EHLO a`, `MAIL FROM:<x@y>`, `STARTTLS`, handshake, then `RCPT TO` without a new EHLO returns `503`; after new EHLO, `RCPT TO` without MAIL returns `503`.
- **IM-05** [imap] 1.2.1: a mailbox name with CR or LF (shared mailboxes) was written as a quoted string and injected response lines into another user's session. Test: create (as another user, through the web or a shared mailbox) a name `x\r\n* 99 EXISTS`; `LIST` of the victim returns it as a literal or refuses creation; the victim's client sees no untagged line the test did not expect. Names with control characters are refused on create and rename everywhere (1.2.2): test over IMAP, web, Sieve `fileinto :create`.
- **IM-06** [imap] 1.1.1: floods of `""` before login or of `(` after it exhausted memory because empty tokens were not counted. Test: 10 million `""` and 10 million `(` each close the connection with `BYE` at the request size limit.
- **SM-05** [smtp-in] 1.3.0 GHSA-38gc: unauthenticated message whose `From` yields no valid author domain is rejected. Test in PA-01.
- **AU-01** [auth] 1.2.2: constant-time comparison for all password schemes and PKCE; credentials no longer logged on decode errors. Test: see AU-30 (timing) and AU-31 (log scan for secrets).
- **AU-02** [auth] 1.2.2: refresh token reuse. A superseded token is accepted only within 60 s; later reuse revokes the grant. Test: rotate, wait 61 s with a test clock, reuse, assert the whole grant dies.
- **AU-03** [auth] 1.2.0, 1.2.3: open IMAP and SMTP sessions end when the account's permissions, password, OAuth grant or app password change or expire; an authenticated submission session is closed with `421 4.7.0` at its next MAIL, DATA or BDAT. Test: open a session, revoke the app password, next command ends the session; same for password change, account disable, second factor enabling.
- **AU-04** [auth, imap, smtp] 1.2.1: an app password could change the account password or remove the second factor. Test: an app-password session cannot reach any account-security endpoint; mail protocols never accept the account password when a second factor is on (docs/mail.md).
- **AU-05** [auth] 1.2.0: auto-ban and rate limits per IPv6 /64; failed logins that trip only the per-login counter ban only the source address, not the account. Test: 100 failures for `alice` from one address do not lock `alice` out from her own address; a /64 rotation does not reset the counter.
- **AU-06** [auth] 1.3.0 (HTTP): cross-site or non-JSON sign-in requests were counted as failed logins, so a web page could get its visitors' addresses banned. Test: failures that arrive with a foreign `Origin` or without CSRF do not count.
- **PA-03** [parser] 1.2.1: S/MIME key harvesting recursed on signed content without a depth limit, stack overflow. Test: 10000 nested `multipart/signed` / `application/pkcs7-mime` layers are cut at the nesting limit, no crash; run in a thread with a small stack.
- **QU-02** [queue] 1.2.4: the live delivery test and the queue refused loopback and unspecified addresses only for plain forms, not IPv4-mapped (`::ffff:127.0.0.1`). Test: MX or A results of `127.0.0.1`, `::1`, `::ffff:127.0.0.1`, `0.0.0.0`, `::`, `169.254.169.254`, RFC 1918 ranges, link-local, are never connected to for remote delivery (SSRF).
- **SM-06** [smtp-in] 1.2.3: the failed-RCPT auto-ban counted failures of other clients behind the same connection state. Test: per-source counters only.
- **QU-03** [queue] 1.2.3: envelope addresses needing quoting are relayed quoted; addresses with control characters are refused; non-ASCII envelope addresses need `SMTPUTF8`. Test: `"a b"@example.org`, `a\@b@example.org`, UTF-8 local part with and without peer SMTPUTF8.
- **IM-07** [imap] 1.2.2: `\Recent` must be rejected in STORE and APPEND; `RENAME INBOX` refused (`NO [CANNOT]`); `RENAME A A/B/C` refused (loop). Test each.
- **IM-08** [imap] 1.2.0: failed `SELECT` closes the previously selected mailbox, so a following `EXPUNGE` cannot act on it. Test: select INBOX, `SELECT nonexistent` fails, `EXPUNGE` returns `BAD/NO` (not state "selected").
- **IM-09** [imap] 0.16.22: `SELECT`, `EXAMINE`, `STATUS` on a shared mailbox require the `r` right. 0.13.4: `GETACL` checked the wrong permission. Test per ACL right and per command (matrix in 5.4).
- **QU-04** [queue] 0.16.23: a DSN that cannot be stored was discarded and the original removed, losing both. Test: fail the DSN insert (revoke the INSERT privilege on the DSN table in the test database), the original stays queued and retries.
- **SB-02** [submission] 1.2.2: Sieve and rules may not send mail for accounts without the send permission. Test: account without `send` has a vacation rule and a redirect rule; neither leaves the system.
- **SM-07** [smtp-in] 0.5.1 and 0.8.1 "DKIM signature length exploit protection" (`l=` tag): see DK-05.
- **SM-08** [smtp-in] 0.5.1: SMTP smuggling protection by sanitising outgoing messages that do not use CRLF. See SM-10..16: we must do both, refuse on receive and normalise on send.
- **AU-07** [auth] 0.9.3: mailbox brute-force protection. See AU-20.
- **WH-01** [web-html] 1.2.0/1.3.0 (HTTP): files served from the user-content path get `X-Content-Type-Options: nosniff` and a sandboxing CSP; application pages send `X-Frame-Options: DENY` and `frame-ancestors 'none'`. Test: every web mailer response has them; attachment downloads have `Content-Disposition: attachment` and `Content-Security-Policy: sandbox`.
- **WH-02** [web-html] 1.2.2: management API read request bodies up to 1 MiB before authentication. Test: a 100 MiB POST to a login URL is cut at 64 KiB without authentication.

### 2.3 Changelog fixes, interoperability with real clients

Each is a test with a scripted client that behaves like the named program.

- **IM-10** Apple Mail (1.2.3, 1.2.4, 0.16.21): pipelined FETCH responses corrupted large literals; responses must come in request order; every command of a pipelined STATUS/FETCH batch gets its tagged completion even when an earlier one fails. Test: pipeline 50 `UID FETCH` with 10 MB bodies plus `STATUS` and a failing command; assert order, byte-exact literals, one tagged reply per tag.
- **IM-11** Thunderbird, Evolution (1.2.1): IDLE sent unsolicited `FETCH` for new messages so clients skipped messages announced by `EXISTS`. Test: deliver while a client runs `UID FETCH`; assert `EXISTS` comes before any response that refers to the new message, and IDLE never sends untagged FETCH for new mail (1.1.1, 1.2.0: announce arrivals before the tagged reply; RFC 9051 5.2).
- **IM-12** Apple Mail (1.2.0): `STATUS` unsolicited during IDLE must carry `HIGHESTMODSEQ`. Test with CONDSTORE enabled.
- **IM-13** Apple Mail (0.10.0, iOS 18): IDLE with command pipelining (`DONE` then the next command in the same packet). Test: send `DONE\r\nA2 NOOP\r\n` in one write.
- **IM-14** Apple Mail (1.0.3): `SEARCH` with nested `OR`/`NOT` from free-text search needs 32 levels. Test: 32 levels works, 33 returns `BAD` (not a crash, not a hang). Deep nesting of 100000 `(` is the DoS test IM-33.
- **IM-15** New Outlook (1.0.2): client quirks keyed on the `ID` command; `UIDONLY` broke "Microsoft Office 365". Test: do not enable optional extensions on `ID` of known-broken clients; keep a table in code with a test per row; start without UIDONLY entirely.
- **IM-16** Samsung Mail (1.3.0): shared mailboxes must not carry `\Sent`, `\Trash` special-use attributes, or the client picks another account's folders. Test: `LIST` with `SPECIAL-USE` shows special-use only for own folders.
- **IM-17** (0.15.3) UTF-7 encoding of mailbox names with characters outside the BMP (emoji, surrogate pairs) was wrong. Test: round trip `"📁 ünï/日本"` through `CREATE`, `LIST`, `SELECT`, `RENAME`.
- **IM-18** (0.12.5, 0.13.3, 0.15.4, 0.13.2) `INBOX` is case-insensitive and normalised on create and rename; `ENABLE UTF8` allowed; `ALREADYEXISTS` response code on create; `OK` for COPY/MOVE of non-existent UIDs; flags copied on COPY/MOVE across accounts; a failed COPY/MOVE because of a concurrent change returns `NO [CONTACTADMIN]` and not a retry loop. Tests per item.
- **IM-19** (0.16.17) `COPY`/`MOVE` into a folder that already holds the message returned `NO [ALREADYEXISTS]` and clients looped. Test: duplicates are accepted or return the existing UID via `COPYUID`.
- **IM-19b** (0.16.14, 0.16.6) pipelined `STORE` and `EXPUNGE` ran out of order; `UID FETCH N:*` missed messages moved in by another session. Test both.
- **IM-19c** (0.16.17) `BODYSTRUCTURE` and `ENVELOPE` must not return raw UTF-8 to sessions that did not enable `UTF8=ACCEPT` (RFC 2047 encoded or MIME-parameter encoded). (0.16.1) `BINARY` fetch. (0.5.1) `ENVELOPE` with no `From` header returns the RFC form, not `NIL`.
- **IM-19d** (0.16.25) A wrong or expired app password answered with an untagged `NO` so clients waited for the timeout. Test: tagged `NO [AUTHENTICATIONFAILED]`, then `BYE` after the failure limit.
- **SM-09** Outlook (0.8.0): `AUTH LOGIN` compatibility. Test: the three LOGIN dialogues Outlook uses (username on the AUTH line, username after a `334` prompt, empty initial response). SASL challenges must be plain base64 without extra text (0.16.0 fixed a `Go ahead` text in the challenge).
- **SM-09b** (0.13.3) Do not send `EHLO` twice when STARTTLS is unavailable. (1.2.0) `RCPT TO:<Postmaster>` without a domain is valid. (0.16.16) `BDAT` without MAIL FROM answers `503`, not `552`. (1.2.0) repeated `EHLO` mid-transaction: stricter validation (resets state). (1.2.0) stricter `ENVID`, `ORCPT`, `AUTH=` parameter validation.
- **QU-05** DSN formats (1.2.2, 0.16.23, 0.16.18, 0.15.0): `message/delivery-status` is 7-bit ASCII (non-ASCII text RFC 2047 encoded); `Original-Recipient` has exactly one `rfc822;`; the DSN `Message-ID` has single angle brackets; DSN reports the address the sender used, not the alias target; no original headers and body in a failure notification to untrusted senders (0.15.0 stripped them). Tests parse the generated DSN with `mail-parser` and check each.
- **QU-06** (1.3.0) Expiry set through DELIVERBY or FUTURERELEASE is kept after a temporary failure. (0.16.17) FUTURERELEASE uses RFC 3339 dates. Test if we implement the extensions; otherwise assert they are not advertised.
- **SM-09c** (1.2.0) Every locally stored message gets `Return-Path` from the envelope sender. Test on all paths (smtp-in, submission, web send, rule redirect).
- **QU-07** (0.16.17, 0.16.18) MTA-STS: certificates are validated whenever an enforcing policy exists, also in a fallback strategy; `testing` mode must not be enforced; `mx` patterns in U-label form; A-label MX hosts (IDN) must deliver; DMARC alignment compares A-labels. (0.16.15) A panic when MTA-STS was disabled and a remote fetched `/.well-known/mta-sts.txt`. Tests in section 6.
- **DK-01** (1.0.2) Relaxed body canonicalisation must ignore whitespace-only trailing lines (RFC 6376 3.4.4); other implementations rejected our `bh=`. Test: sign with us, verify with `mail-auth` and with a second implementation (OpenDKIM or `dkimpy` in a container, if allowed on the build machine) over bodies ending in `\r\n \r\n\t\r\n`.
- **DK-02** (1.2.3) A signature that does not cover `From`, or repeats a tag, fails. Test in section 6.
- **MI-01** (1.3.0 EWS, not ours) RFC 2047 encoded words in address headers and Subject must be decoded for clients that show raw `=?UTF-8?...?=`. Same for our web mailer and IMAP `ENVELOPE`. Test with names that mix encodings and a split multibyte character across two encoded words.
- **MI-02** (0.16.0 / 1.1.1) Duplicate suppression: a message is not dropped as duplicate when the stored one with the same `Message-ID` in the mailbox is a draft. Test.
- **SM-09d** (0.16.19, 1.2.0) Address matching is case-insensitive for domains but local parts are never lowercased on storage or relay (0.13.2 stopped it); `is_local_*` must match mixed case. Test `Alice@Example.ORG` delivers to `alice@example.org` and is relayed with the original local part.

## 3. SMTP smuggling and framing (smtp-in and submission)

Background: SEC Consult, December 2023 ("SMTP Smuggling"): sender and receiver disagree on where DATA ends, so a message contains a second envelope. Variants: `<LF>.<CR><LF>`, `<LF>.<LF>`, `<CR>.<CR><LF>`, `<CR>.<LF>`, `<CR><LF>.<CR>`, `<CR><LF>.<LF>`, `\n.\r\n` after a lone `\r`, NUL in front, and 8-bit or `\r\r\n`. The only valid terminator is `<CR><LF>.<CR><LF>`. `smtp-proto` has this as a test table (its `data_receiver` test treats `\n.\r\n` and `\r.\r` as data); rely on it but re-test at our layer.

Policy:
1. Receive (smtp-in, submission): the end of data is exactly CRLF.CRLF. Bare LF, bare CR inside data: **reject the message** with `554 5.6.0` after reading to the real terminator (Postfix 3.9 `smtpd_forbid_bare_newline=reject` style), on submission always, on port 25 always. No normalisation on port 25. A client that sends bare LF must be told, so real client bugs are visible.
2. Send (queue): every message leaving gets re-serialised with CRLF only and dot-stuffed, whatever the stored form; the stored form is CRLF only by construction (web send, IMAP APPEND convert on input, APPEND with bare LF is converted not rejected because Apple and others APPEND LF text: see IM-40).
3. The line-length limit in DATA is 998 plus CRLF for relay; longer lines on submission are wrapped by the web mailer, accepted from clients (they send quoted-printable or base64 text lines up to 76; `mail-send` style 4247-octet lines were a real problem in Stalwart 0.16.x calendar mails, which a strict relay rejected, changelog 0.16.16).

Tests (smtp-in and submission, one socket test each, parameterised over both listeners):

- **SM-10** given `DATA`, when the body contains `\n.\r\nMAIL FROM:<a@b>\r\nRCPT TO:<c@d>\r\nDATA\r\nSubject: x\r\n\r\nsmuggled\r\n.\r\n` then the server returns one `554 5.6.0` (or one `250` if we chose to accept) and **exactly one message and no second transaction** exist in the queue and mailboxes; no command inside the body ran.
- **SM-11** same for `\r.\r\n`, **SM-12** `\n.\n`, **SM-13** `\r.\r`, **SM-14** `\r\n.\n`, **SM-15** `\r\n.\r` followed by `\n`, split across TCP segments at every offset (a test helper writes the byte stream in 1-byte chunks and in random chunks with a seed printed on failure).
- **SM-16** `\0` and 8-bit bytes in front of the dot; `\r\r\n.\r\n`; whitespace before the dot (`\r\n .\r\n` is data).
- **SM-17** dot-stuffing: lines `..`, `.a`, a message ending with an unstuffed `.` line inside a base64 body are unstuffed exactly once; result byte-equals the sent message.
- **SM-18** pipelining: `MAIL`, `RCPT`, `DATA` in one write, then the body and `QUIT`; server accepts only if `PIPELINING` is advertised; a group that includes `STARTTLS`, `AUTH`, or `DATA` followed by a command is handled per RFC 2920 (those commands end a pipeline group): bytes after `STARTTLS\r\n` are discarded (see SM-20), bytes after `AUTH` data are not interpreted before the AUTH finishes.
- **SM-19** outbound: a message in the queue (created through every path) whose stored bytes contain a lone LF or CR (inject it through a repository-level function in a test) is not sent with that byte pattern; the receiver (a test server speaking our own receive code in a second port) sees CRLF only. Also a body line `.` is stuffed.

BDAT (CHUNKING):

- **SM-40** `BDAT n LAST` where n larger than max size answers `552 5.3.4` immediately without reading the chunk (and closes if the client keeps sending).
- **SM-41** chunk sizes summing above the limit: refused when the running sum passes the limit; the received partial data is dropped.
- **SM-42** `BDAT 0 LAST`; `BDAT` without a prior `MAIL`/`RCPT` (`503`); `DATA` after `BDAT` and `BDAT` after `DATA` (`503`); another command between chunks (`503` and the transaction is reset).
- **SM-43** a BDAT chunk containing `\r\n.\r\n` is data, never a terminator; a BDAT chunk containing bare LF is handled by the same bare-LF rule as DATA (the check runs over the whole chunk sequence, a CR at the end of one chunk and the LF at the start of the next is a CRLF).
- **SM-44** `BDAT` size with 20 digits or a negative sign is `501`, not an integer overflow (`smtp-proto` has digit limits `MAX_EXACT_SIZE_DIGITS`; assert at our layer).
- **SM-45** timeouts apply between chunks; a client that sends `BDAT 1000000` and then stalls is disconnected at the data timeout.

## 4. STARTTLS and TLS (smtp-in, submission, imap)

Background: CVE-2011-0411 (Postfix, and similar in Kerio, Cyrus, Exim, Sendmail), where plaintext that arrives together with the STARTTLS command is interpreted after the handshake as if it were protected. Poddebniak et al., "Why TLS is better without STARTTLS" (USENIX Security 2021) adds: response injection, "NO STARTTLS" (a man in the middle strips the capability or answers an error; clients that carry on in plaintext), mixed up server and client states, and the recommendation of implicit TLS (465, 993) for submission and IMAP.

Requirements:
1. Submission and IMAP are advertised with implicit TLS first (465 and 993); 587 and 143 exist but never accept credentials before STARTTLS.
2. After `STARTTLS` and `220 Ready`, the receive buffer is emptied before the handshake and any bytes that were in it are an error: close the connection (stricter than Stalwart, which discards them).
3. After a successful handshake all session state is reset (SM-04).
4. TLS 1.2 minimum, 1.3 preferred; no compression; modern suites only; no client renegotiation; the certificate reload must not fall back to a self-signed certificate (Stalwart 1.3.0 and 1.2.2 fixed exactly that, twice): a failed reload keeps the loaded one, a failed load at startup keeps the listener closed, never plaintext.
5. Client side (delivery and the web mailer's SMTP): STARTTLS is never "optional with silent fallback" for submission to a configured relay; for MX delivery fallback is allowed only when no MTA-STS policy and no DANE exists (section 6).

Tests:

- **SM-20** given a plaintext connection, when the client sends `STARTTLS\r\nMAIL FROM:<a@b>\r\n` in one packet (and the variants `STARTTLS\r\nAUTH PLAIN <base64>\r\n`, `STARTTLS\r\nRCPT TO:...`), then the server closes the connection or answers only the `220` and, after the handshake, no `MAIL` effect exists (assert through the session log and through state). Variants: bytes appended to the same TCP segment as the ClientHello.
- **SM-21** `AUTH`, `MAIL`, `RCPT`, `DATA` before STARTTLS on submission over 587: `530 5.7.0 Must issue a STARTTLS command first`. AUTH is not advertised in EHLO before TLS. `AUTH` attempted anyway returns `530` and the credentials are not checked (assert: no auth-failure counted and no password hash computed).
- **SM-22** a second `STARTTLS` inside TLS returns `503`; `STARTTLS` with a parameter returns `501`.
- **SM-23** EHLO response after the handshake is recomputed (AUTH appears only now).
- **SM-24** TLS before the first byte: a client that never completes the handshake is dropped at `tlsTimeout` (30 s); 1000 half-open handshakes do not block other connections (per-IP cap).
- **SM-25** protocol floor: TLS 1.1 and 1.0 ClientHello fail the handshake; SSLv3 and compression flags are refused.
- **SM-26** (cert hygiene) a listener whose certificate file is missing does not start in plaintext; the process exits or the listener stays down and `mail:serve` exits non-zero.
- **IM-20** same as SM-20 for IMAP: `A1 STARTTLS\r\nA2 LOGIN u p\r\n` in one packet: no login after the handshake; the literal-continuation variant `A1 STARTTLS\r\nA2 LOGIN {1}\r\n` too.
- **IM-21** `LOGIN`, `AUTHENTICATE PLAIN` before TLS: `NO [PRIVACYREQUIRED]` and `LOGINDISABLED` in the greeting and CAPABILITY; `STARTTLS` after login: `BAD` (IM-03).
- **IM-22** "NO STARTTLS" (client side, if the web or a connector ever speaks IMAP/SMTP as a client, for the import from another IMAP server in step 1): a server that answers `NO`/`BAD` to STARTTLS or does not advertise it must make the import fail, never continue in plaintext; test with a stub server of ours.
- **TL-01** [queue, auth] outbound to an MX with a certificate for another name, expired, self-signed: with no MTA-STS/DANE the delivery continues in cleartext only if the TLS policy says "opportunistic"; with MTA-STS enforce or DANE it fails and retries. The test server runs on loopback with generated certificates.

## 5. Open relay, spoofing, enumeration (smtp-in and submission)

### 5.1 Relay matrix (SM-50)

One test, generated table, 2 (auth) x 2 (MAIL FROM local/foreign) x 2 (RCPT local/foreign) x 2 (port 25 vs submission) x 2 (TLS vs plain) = 32 rows, asserting the exact reply code and that nothing was queued on refusal. Expectations:

| port | auth | MAIL FROM | RCPT TO | expected |
| --- | --- | --- | --- | --- |
| 25 | no | foreign | local | accept (receiving) |
| 25 | no | local | local | accept, but SPF/DMARC decide (internal domain from the internet is forged; see SM-53) |
| 25 | no | any | foreign | `554 5.7.1 Relay access denied`, counted by the abuse ban |
| 25 | yes | any | foreign | `530`/`554`: authentication is not offered on 25; AUTH there returns `503`/`538` |
| 587/465 | no | any | any | `530 5.7.0 Authentication required` at MAIL FROM (before RCPT is looked at) |
| 587/465 | yes | own address | local or foreign | accept |
| 587/465 | yes | foreign | any | `553 5.7.1 Sender address rejected: not owned by you` |

Also: relaying through a `%`, `!`, or source route (`RCPT TO:<user%external.org@local>`, `RCPT TO:<@a.example:user@b.example>`, `RCPT TO:<"user@external.org"@local>`) is refused or treated as a local part that does not exist: **SM-51**. Case, trailing dot (`example.org.`), IDN A-label vs U-label forms of local domains are matched once, in one normalisation function: **SM-52** (Stalwart 0.16.18 and 0.16.19 had misfires on exactly these).

### 5.2 Sender identity

- **SM-53** unauthenticated mail on port 25 with `MAIL FROM:<local-user@local-domain>` and header `From: ceo@local-domain`: not rejected outright (mailing lists and forwarding exist), but marked `Authentication-Results: ... spf=fail/none dmarc=...` and our own domain's DMARC policy is applied to our own domain like any other; if we publish `p=reject`, such mail is rejected. Never delivered with a "trusted internal" flag.
- **SB-10** authenticated as `alice@a.example`, `MAIL FROM:<bob@a.example>`: `553 5.7.1`. Also `MAIL FROM:<alice@a.example>` allowed; `alice+tag@a.example` allowed (Stalwart 1.2.3); an alias of Alice's allowed; an address of a group she belongs to allowed only if the group grants "send as" (0.13.2); the empty sender `<>` refused on submission.
- **SB-11** header `From`/`Sender` check on submission: authenticated as Alice, envelope own, but header `From: bob@a.example` (or `From: "Bob" <bob@a.example>, alice@a.example`, or two `From` headers, or `From:` with a group syntax, or a `From` with a bare CR): `553 5.7.1 From header not owned`. The policy is: every address in `From` and `Sender` must be an identity of the account. `Reply-To` is free. A display name that contains another address (`"bob@a.example" <alice@a.example>`) is allowed but flagged by the web mailer on display (WH-30).
- **SB-12** submission adds missing `Date` and `Message-ID`, and always rewrites the `Received` line (client address of the session). Client-supplied `Received` and `Authentication-Results` headers on submission are removed or prefixed; on port 25 an inbound `Authentication-Results` and `X-*` internal headers claiming our authserv-id are removed before ours is added (RFC 8601 section 5): **SM-54**.
- **SB-13** `Bcc` is stripped from the stored copy that goes out and from the copy delivered to recipients; kept in the sender's Sent copy only. Test with local and remote recipients.
- **SB-14** account without the right to send (disabled, quota, rate) gets `550 5.7.1` or `452 4.5.3`; rate: per account N messages and M recipients per hour (ours 100 and 500 in step 1), per source IP, and per address. Test that a burst is cut and that the counter survives a restart (stored in PostgreSQL via `crates/core/src/throttle.rs`).
- **SB-15** limits for the number of recipients of one submission (100) and of the total per day, also when sent as many 1-recipient messages.

### 5.3 Enumeration

- **SM-55** `VRFY` and `EXPN` return `502 5.5.1 Command not implemented` for everyone, authenticated or not (Stalwart enables them for authenticated users; we do not).
- **SM-56** `RCPT TO` for an existing and a non-existing local user on port 25: same latency within noise (p50 difference under 5 ms over 1000 samples) and, after N failures, the same delay and ban path. Existence is revealed by `550 5.1.1`; that is normal for SMTP, so limits instead of secrecy: 5 failures per session, ban after the abuse rate. On submission an unknown recipient of our own domain is an error to the user and fine.
- **SM-57** catch-all and sub-addressing do not make `RCPT` answer differently for a disabled account than for a missing one (both `550 5.1.1`).
- **AU-20** login: unknown user, wrong password and disabled account give the identical response string and the same latency distribution (a dummy password hash is computed for unknown users). Test with 500 samples each, assert medians within 10 percent; run in CI as a loose bound and by hand as a strict one.
- **AU-21** IMAP `LOGIN`, SMTP `AUTH` and web login share one failure counter per account and per source; a login that succeeds over IMAP does not reset the counter of another source.
- **QU-10** backscatter: a message accepted at DATA is never bounced to the envelope sender if it came from the internet and failed *after* acceptance, unless the sender passed SPF or DKIM aligned (DSN only to authenticated senders and to senders whose SPF passed). Better: refuse at RCPT and DATA (no accept-then-bounce) for unknown users and over-quota; a bounce is for local submissions only. Test: forged `MAIL FROM:<victim@other.example>` to a local user whose mailbox is full: the reply is `452`/`552` during the session; nothing is queued for `victim@other.example`.
- **QU-11** DSN loop: a message with `MAIL FROM:<>` that bounces never bounces again; `Auto-Submitted: auto-replied|auto-generated` and `Precedence: bulk|list|junk` get no vacation or DSN; more than 50 `Received` headers is refused (limit table).
- **QU-12** DSN content: the returned part is headers only for unauthenticated origins, never the body (Stalwart 0.15.0 changed this).

## 6. Authentication of messages and transport policy (needed from step 2; the code paths exist in step 1)

### 6.1 DKIM verification and signing (`mail-auth`)

- **DK-03** signature with `l=` (body length) smaller than the body: the result must be marked "body partially signed" and DMARC treats it as not aligned for policy `reject`; policy: accept the signature only if `l=` equals the whole body or is absent (stricter than Stalwart; `l=` is the replay and append attack). Test: signed message, an attacker appends a second `text/html` part after the signed length; verification result is `fail` or `neutral`, never `pass`.
- **DK-04** DKIM replay: a valid signed message re-sent by a third party to many recipients (the signature stays valid). We cannot stop it by verification; we limit it: sign `To`, `Cc`, `Date`, `Subject`, `Message-ID`, `From` and also `Reply-To`, `In-Reply-To`, `References`, `MIME-Version`, `Content-Type`; over-sign (list headers twice) so that added headers break the signature (header addition attack, RFC 6376 section 8.15); add `x=` expiry (7 days) to our signatures; the inbound reputation (per signing domain rate) is a step 4 item. Test: add a second `Subject:` or `From:` header above the signed one; verification fails because of the over-signing.
- **DK-05** `h=` must contain `from`; `d=` must be the `From` domain or its organisational parent for alignment; duplicate tags fail (Stalwart 1.2.3); `a=rsa-sha1` is ignored, RSA keys under 1024 bits are not accepted, 1024 only as `neutral`; `t=y` (testing) never counts as pass; very long `b=`/`bh=`, 100 signatures on one message (verify at most 5, in order), recursion of key records, a DNS TXT answer of 64 KiB, and `i=` outside `d=`. Tests per item.
- **DK-06** `bh=` mismatch after a mailing list added a footer is `fail` (not a crash) and ARC (6.3) may repair it.
- **DK-07** signing: we only sign for domains we host and only for authenticated or local origin; the private key never leaves `crates/core`; key rotation keeps the old selector published until `delete_after`; if signing fails the message is queued unsigned **and an audit event is written** (Stalwart 0.16.25: rotation failure meant unsigned mail without notice).

### 6.2 SPF and DMARC

- **SP-01** SPF evaluation stops at 10 DNS-querying terms and 2 void lookups with `permerror`; `include` loops terminate; macros (`%{i}`, `%{d}`) with 100 `.` labels terminate; TXT with 2 SPF records is `permerror`. HELO and MAIL FROM are both checked; null sender uses HELO. Tests with a local DNS server returning crafted records (a generated resolver, no real DNS).
- **SP-02** the SPF `Received-SPF` header added by us uses our authserv-id and is stripped if the sender supplied one (SM-54). Authenticated submission skips SPF.
- **DM-01** DMARC alignment: strict vs relaxed for `adkim` and `aspf`; organisational domain by Public Suffix List (a vendored copy with its date and source, updated by a task; test with `co.uk`, `gov.in`: Stalwart 0.16.x rejected valid recipients on public suffixes in JMAP submission); DKIM-aligned `d=` taken from each signature; temp DNS failure is `temperror` and defers (`451`) when the policy is `reject` and we cannot decide (Stalwart 0.16.22).
- **DM-02** DMARC applies to the domain a user sees in `From` (PA-01); multiple `From` headers or multiple addresses with different domains: reject `550 5.7.1`; `From` missing: reject on port 25 from untrusted sources.
- **DM-03** `p=reject` and `p=quarantine` are honoured only if the evaluation is `fail`; `pct` sampling is deterministic for tests; `sp=` for subdomains; `np=`/`psd` (DMARCbis RFC 9989) not before step 4.
- **DM-04** forwarded and list mail: do not reject on a DMARC fail when ARC says the previous hop validated and we trust that sealer (6.3); default no trusted sealers.
- **DM-05** reports: DMARC aggregate reports to external domains only after the `_report._dmarc` authorisation record is found (RFC 7489 section 7.1) and never to local domains (0.16.20); sizes bounded (SM-02).

### 6.3 ARC (`mail-auth`)

- **AR-01** chain verification: instance numbers 1..n without gaps, `cv=fail` anywhere sinks the chain, `i` beyond 50 refused (limit table), signature covering `ARC-Authentication-Results` of the same instance, a replayed old chain on a new body fails the seal check. We seal only when we forward or relay (lists, rule redirect), never on plain local delivery. Test: build chains with a test key, mutate each field.
- **AR-02** ARC alone never changes a DMARC verdict; only a configured list of trusted sealer domains can (DM-04).

### 6.4 Header and address edge cases (feeds PA-01)

`From` variants to feed through the parser, the DMARC code, the IMAP `ENVELOPE`, and the web display; all four must produce the same address or all must reject:

`From: a@evil.example\r\n` with embedded `\r`; `From: victim@good.example (a@evil.example)`; `From: <victim@good.example>, <a@evil.example>`; `From: "x@good.example" <a@evil.example>`; `From: victim@good.example@evil.example`; `From: victim@good.example\0@evil.example`; folded domain `victim@good.\r\n example`; domain with a comment `victim@good(.evil).example`; `From: a@evil.example\r\nFrom: victim@good.example` (two fields); a group `From: g: a@evil.example, b@good.example;`; IDN A-label vs U-label; trailing dot; uppercase; quoted local part containing `@`.

### 6.5 MTA-STS, DANE, TLS-RPT (outbound and own policy)

- **MT-01** policy fetch only over HTTPS with a valid certificate for `mta-sts.<domain>`, no redirects, body limit 64 KiB, timeout 30 s, cached for `max_age` (cap 1 year), `id` change in the DNS record triggers refetch; if the fetch fails and a cached policy exists, keep using it. Tests with a local HTTPS server.
- **MT-02** `mode: enforce`: MX not matching `mx:` patterns (wildcard matches exactly one label; U-label vs A-label: 0.16.18) is not used; certificate must validate for the MX host name; failure is a temporary error and retried, never delivered in cleartext. `mode: testing`: delivered anyway, a TLS-RPT failure counted. `mode: none` ignores.
- **MT-03** downgrade: with a cached enforce policy, an attacker that removes the `_mta-sts` TXT record or blocks the HTTPS fetch does not cause cleartext delivery until the cache expires. STARTTLS stripping (the server's EHLO shows no STARTTLS) under enforce: fail.
- **MT-04** DANE (RFC 7672): TLSA lookups only through a DNSSEC-validating resolver (Stalwart 0.16.24: MX lookups through the validating resolver even if DANE is off); usages 2 and 3 only (usage 0/1 ignored for SMTP); a TLSA record set that is all unusable means fail closed; certificate name checks follow the MX name for 3 1 1; CNAME chains; bogus answer is a temporary failure. Local resolver stub in tests.
- **MT-05** our own policy: `mta-sts.txt` lists only our MX hosts, is served over TLS with our certificate, is generated from the actual configuration (a test compares the two); `_smtp._tls` TLS-RPT record; our reports never loop (Stalwart 0.12.4: reports about reports).
- **MT-06** DNSSEC resolver edge: mixed-case MX names in signed answers (1.3.0 fix) validate; assert with a test zone.

## 7. IMAP-specific attacks (imap)

### 7.1 Literals and memory

- **IM-30** `LITERAL+` (RFC 7888) and `LITERAL-`: `{n+}` is accepted only with `n` at most the limit for that command (sync literals as well); an oversized literal in a non-sync form is **not** acknowledged and the connection is closed (an attacker that sends `{4294967295+}` must not make the server reserve memory; reserve incrementally, never `Vec::with_capacity(n)` from the client's number); `{n}` over the limit gets `NO [TOOBIG]` before the `+ ` continuation. Before login only `LOGIN`/`AUTHENTICATE` literals up to 256 bytes.
- **IM-31** many small literals: 100000 `{1+}\r\nx` arguments in one command are cut by the request size limit that counts overhead per token (IM-06).
- **IM-32** APPEND of 50 MiB with a slow client (1 byte/s after the first 1000 bytes): dropped at the idle timeout; memory held is bounded by the in-flight chunk, the body streams to the blob store; 16 parallel such APPENDs from one account stay under a global memory budget (a semaphore on in-flight literal bytes; the 17th connection fails at login by the per-account limit).
- **IM-33** nesting: `SEARCH` with 10^6 `(`, `NOT NOT NOT ...`, `OR` chains of depth 10^5, and `FETCH` body-section specifiers `BODY[1.1.1.1...]` with 10^5 numbers, `BODY.PEEK[HEADER.FIELDS (a a a ... 10^5)]`: reply `BAD` before allocating the tree, the recursive descent has an explicit depth parameter (32) and stack safety is proven by a test that runs it on a 64 KiB thread stack.
- **IM-34** sequence sets: `1:*` on a mailbox with 5 million messages for `FETCH 1:* (BODY[])`, `STORE 1:* +FLAGS`, `SEARCH ALL`, `COPY 1:*`: streaming response with a write timeout, no collection of all results in memory, bounded per command (`MESSAGELIMIT`), `ESEARCH` with `MIN`/`MAX`/`COUNT` computed in SQL; pathological sets `1,1,1,1,...` 10^6 times, `1:2,2:3,3:4,...` overlapping ranges, `4294967295:1`, `0`, `*:*`, `-1`, `1:0`: validated, normalised and deduplicated before use; `UID` sets above `UIDNEXT` are ignored, not an error. Test uses a generated mailbox of 200000 tiny messages (insert through core in bulk) and asserts time and memory for each command.
- **IM-35** the server must send `EXISTS` for new mail before responses that refer to it (IM-11) but must not loop: 1000 deliveries during one long FETCH do not produce an unbounded queue of untagged responses per session (coalesce).
- **IM-36** response flood: a client that sends 10000 `NOOP` and never reads; the write buffer is capped, the connection is closed at the write timeout (SW 1.2.0).
- **IM-37** `SEARCH` text and header: `SEARCH TEXT` on 1 million messages is served from the index with a time limit; a regex-like pattern is not interpreted; `SEARCH CHARSET` unknown gives `NO [BADCHARSET]`; strings with NUL are `BAD`; the SQL is parameterised (no string built from the pattern; `LIKE` metacharacters `%` and `_` escaped). SQL injection test: mailbox names, search strings, flag names, header field names containing `'`, `"`, `;`, `\`, `%`, `_`, backtick, and a 1 MiB string.

### 7.2 Mailbox names

- **IM-40** UTF-7 (modified, RFC 3501 5.1.3): invalid encodings return `NO`/`BAD`, never a panic: unpaired `&`, `&-` handling, `&AGE-` for printable ASCII (non-canonical form, must be refused or canonicalised so that `&AGE-` and `a` are the same mailbox, never two), base64 with bad padding, lone surrogates, overlong sequences, `&` at the end, shift sequences not terminated, a 10 MB `&...-`. The canonical stored form is UTF-8 NFC; names that differ only by normalisation or case (`INBOX` is case-insensitive, others not) collide on purpose. A mailbox whose name decodes to a different path than it appears to (`..`, `.`, empty segments, leading or trailing separator, `/` and `\` in a segment depending on the separator, NUL, control characters C0 and C1, U+2028/2029, bidi overrides U+202E, zero-width characters): refused at CREATE and RENAME (control characters: Stalwart 1.2.2).
- **IM-41** path traversal: no mailbox name is ever used as a file system path, a blob key or an SQL identifier; `CREATE "../../etc/passwd"`, `CREATE "a/../../b"`, `CREATE "~"`, names that equal reserved names (`.`, `..`, `NUL`, `CON`, `Trash` collisions with special use): stored as plain data, `LIST` returns them literally or they are refused; assert no file outside the blob root is created or read (run the test with the blob root in a temp dir and compare a tree hash before and after).
- **IM-42** limits: depth 10, name 255 bytes (also single-level names, SW 1.0.2), 250 mailboxes, `RENAME` into own subtree refused (IM-07), concurrent `CREATE` of the same name yields one mailbox (database unique constraint; test with 20 parallel connections), `DELETE INBOX` refused, `RENAME INBOX` refused, `DELETE` of a mailbox with children follows RFC (`\Noselect`), `SUBSCRIBE` to nonexistent names allowed per RFC but bounded (1000).
- **IM-43** shared mailboxes: names of other users never reach a client unescaped (IM-05), special use hidden (IM-16), rights enforced for each command (matrix 5.4), a sharee cannot grant more than it holds (SB-01), the owner cannot be locked out, `LISTRIGHTS`/`MYRIGHTS` consistent with enforcement.

### 7.3 Command and session semantics

- **IM-50** state machine: every command in every state (not authenticated, authenticated, selected, logout) from a table, with the expected `BAD`/`NO`; `SELECT` failure closes the selection (IM-08); a tag that is empty, contains `+` first, contains `(`, `)`, `{`, `%`, `*`, `"`, `\`, control characters, or is 2000 bytes long: `BAD`; the same tag used twice at once is `BAD`.
- **IM-51** concurrent commands on one connection: pipelining is allowed for commands that do not depend on each other (RFC 9051 5.5), but **a bounded number** are outstanding: 16 outstanding tagged commands; the 17th waits (back pressure), the total pending bytes are capped by the request size limit; `STORE`/`EXPUNGE`/`FETCH` order is preserved (IM-19b); `IDLE` plus pipelined commands (IM-13).
- **IM-52** `IDLE`: no output other than untagged updates; `DONE` required; any other line ends IDLE with `BAD` and keeps the session; maximum 29 minutes then the server sends `BYE` (or a `* OK still here`), 1000 IDLE connections hold no per-connection thread and no database connection (LISTEN/NOTIFY or an in-process broadcast, test with 2000 idle sockets and a connection pool of 10); revocation (AU-03) ends IDLE within 5 s.
- **IM-53** `CONDSTORE`/`QRESYNC`: `ENABLE QRESYNC` enables CONDSTORE (0.5.1); `SELECT (QRESYNC (uidvalidity modseq known-uids))` with a `known-uids` set of 10^6 ranges is bounded; stale `UIDVALIDITY`; `VANISHED (EARLIER)` after a mailbox with 10^6 expunges is streamed and capped; a missing UID in `SELECT QRESYNC` does not panic (0.3.7).
- **IM-54** `UIDVALIDITY` changes only when the mailbox is recreated; UIDs never go down or repeat (a property test on random sequences of APPEND, EXPUNGE, MOVE, COPY, restart); `\Recent` is session-local (IM-07).
- **IM-55** `APPEND`: date-time and flags parsed strictly; `\Recent` refused; a message with bare LF is converted to CRLF (many clients send LF); bytes `\0` accepted as data but not in headers; the stored message parsed once with the limits table; a message over `maxMessageSize` gets `NO [TOOBIG]` before the literal continuation is sent; APPEND to a mailbox on a read-only share is `NO [NOPERM]`; `APPENDLIMIT` advertised and equal to the limit; a `UTF8` APPEND (0.3.8) with 8-bit headers works.
- **IM-56** `AUTHENTICATE`: `SASL-IR`; the continuation line is capped at 8 KiB and `*` cancels; `PLAIN` with an authorization identity different from the authentication identity is refused (no proxy login unless an admin mechanism exists); `XOAUTH2` and `OAUTHBEARER` tokens: expired, wrong audience, wrong scope, wrong issuer, revoked grant (AU-03), failures counted for the ban (Stalwart 1.2.1), the error JSON challenge handshake (RFC 7628: an empty client response after the error) completes without hanging.
- **IM-57** `ID`: client strings logged escaped; parameter count capped at 30 and size at 1 KiB (RFC 2971); never used for authorization decisions, only for quirks (IM-15).
- **IM-58** FETCH `BODYSTRUCTURE`, `BODY[section]<partial>`, `BINARY`, `ENVELOPE` on the hostile corpus from section 9 (cycles, depth 1000, 100000 parts, boundary with 100000 `-`, `message/rfc822` inside `message/rfc822` 200 deep, truncated multiparts, a header line of 10 MB, a header block of 100000 lines, base64 with 1 GB of `=`): each returns within 1 s, memory bounded, result syntactically valid IMAP (a strict parser, `imap-codec`, parses our response).
- **IM-59** an unauthenticated connection count: a client that opens 5000 connections and sends nothing is limited to the per-IP cap; the 11th gets `* BYE Too many connections` or a TCP close; loiterer ban applies (limit table).
- **IM-60** response injection: any server-generated text that includes client or message data (mailbox names, flag names, tag, error text containing the offending command, the `ID` echo, header values in `ENVELOPE`) is quoted, literal-ised, or has CR/LF/NUL stripped. Property test: random byte strings in each client-controlled position never yield a response line that a strict parser reads as a second response.

### 7.4 Rights matrix (IM-70)

Generated: ACL rights `l r s w i p k x t e a` (RFC 4314) x commands `LIST LSUB SELECT EXAMINE STATUS FETCH STORE APPEND COPY MOVE EXPUNGE CREATE DELETE RENAME SETACL GETACL MYRIGHTS` x (owner, sharee with exactly one right, sharee with none, stranger). The expectation table is written by hand from the RFC, not computed by the code under test.

## 8. Authentication, accounts, sessions

- **AU-10** mail protocols accept: app passwords, OAuth tokens (XOAUTH2, OAUTHBEARER). The account password only if the account has no second factor and the administrator allows it; with a second factor on, `535 5.7.8` and a counted failure. Test the matrix (password, app password, token) x (no 2FA, 2FA) x (SMTP AUTH, IMAP LOGIN, IMAP AUTHENTICATE).
- **AU-11** app passwords: stored as slow hashes (argon2id; Stalwart default), shown once, scoped to protocols (mail only, calendar only), revocable, last-use recorded with address, a limit per account (SW 5), optional address restriction; a revoked one fails within 5 s on open sessions (AU-03).
- **AU-12** SASL `PLAIN`/`LOGIN` inputs: NUL separators, 10 MB base64, invalid base64, authzid, UTF-8 normalisation (SASLprep or the same rule as the web login: test that the same password works over web, IMAP and SMTP), an empty password is refused without touching the hash, passwords up to 128 bytes (SW max) and 1000 bytes do not cause an expensive hash (hash input capped after a prehash or length check before hashing).
- **AU-13** failure delay: 5 s after a failed AUTH in SMTP, applied without blocking other connections (async sleep, test with 100 parallel failures that total wall time is about 5 s), then disconnect after 3.
- **AU-30** timing: success, unknown user, wrong password, locked account: the response time distributions are equal within noise (see AU-20 for the method). Constant-time comparison for every secret comparison (tokens, PKCE, HMAC, app passwords, API keys): a lint-like test greps our mail crates for `==` on secret types and requires the constant-time helper (the xtask check list gets an entry if it works out).
- **AU-31** log hygiene: no credential, token, SASL data or message content in logs; the test runs a full session with the password `S3cr3t-PW-marker`, a token and a message body marker, and greps all captured log output and audit rows for the markers. Log lines include the account and the source address.
- **AU-32** CSRF and origin for the web mailer: send, delete, rule changes only with CSRF token (framework), `SameSite=Lax` cookies, no mail action through GET.
- **AU-33** audit: login success and failure, app password creation, rule creation (forward rules in particular, since attackers use them), identity creation, export. Test each writes an audit row.
- **AU-34** automatic forwarding and redirect rules to external addresses need the permission and are rate limited and visible in the UI (a typical account-takeover persistence).

## 9. Parser and MIME (parser)

- **PA-10** a corpus directory `tests/data/mime/`, all generated by a script in the repository (never real mail): nested multipart depth 1..2000, 100000 parts, boundary collisions, boundary longer than 128 bytes (the `mail-parser` needle limit), missing final boundary, `Content-Type` with 10000 parameters, RFC 2231 continuations with 100000 segments, RFC 2047 encoded words of 1 MB and malformed (`=?utf-8?b?`, unknown charset, charset `utf-7`, `x-user-defined`, `iso-2022-jp` escapes, shift-JIS ending in a lead byte), base64 and quoted-printable with huge whitespace runs, `Content-Transfer-Encoding` of nested encodings (3 levels allowed), `message/rfc822` cycles (IM-02), `message/partial`, headers with NUL, bare CR, 1 MB values, 70000 header lines, folded line of 5 MB, duplicate `Content-Type`/`Content-Transfer-Encoding`, `Content-Type: multipart/mixed` without boundary, a part that declares `multipart/mixed` but has the boundary of the parent. Each file is parsed in a unit test with a time and memory budget; the fuzz target (`cargo fuzz`, a `fuzz/` directory with `mime_parse`, `smtp_command`, `imap_command`, `address_list`, `dkim_signature`, `dmarc_record`, `spf_record`, `mta_sts_policy`, `utf7_mailbox`) uses the same corpus as seed. A CI job runs 60 s per target per push and a long job nightly. A crash is a release blocker.
- **PA-11** differential tests: the same bytes through our IMAP `BODYSTRUCTURE`, our web renderer, our DMARC author selector and our DKIM header selection give the same part tree and the same `From` (the PA-01 class: two parsers, two answers). One parse, shared result, enforced by types: the web and IMAP get a `ParsedMessage` from one function.
- **PA-12** attachment MIME confusion: `Content-Type: image/png` with HTML bytes; `filename="a.pdf\0.exe"`; `filename="invoice.pdf‮exe.txt"` (right-to-left override, shown with the override visible or stripped); `filename*=UTF-8''..%2f..%2fetc%2fpasswd`; the filename is never a path: strip directory parts and control characters, 255 bytes; duplicate `filename` and `name` parameters that disagree: take one rule consistently and show the safe one; `Content-Disposition: inline` with `text/html` is shown as attachment (WH-20); `multipart/related` `cid:` parts (WH-24); `application/octet-stream` with PE or script magic bytes get "dangerous type" treatment in the UI (extension and sniffed type compared, mismatch is flagged: Stalwart tags `MIME_BAD` when they differ, 0.16.19).
- **PA-13** decompression and archive handling (preview, search, virus scan later): zip bombs (42.zip), nested zips, symlinks inside zips, path traversal entries, 10^6 entries: extraction only in the sandbox child (`crates/render` pattern), with rlimits and a wall-clock timeout; never in the server process. Applies to DMARC and TLS-RPT report zips and gzip too (SM-02).
- **PA-14** charset handling: a message labelled `utf-8` with invalid bytes is displayed with replacement characters, never panics, never fails the delivery; headers in raw 8-bit are accepted (no `501`), stored as is.
- **PA-15** size accounting: the size reported in IMAP (`RFC822.SIZE`), the size limits, and the quota use the stored octets; line count and sizes do not overflow on a 4 GiB claim (usize arithmetic on 32-bit is checked with `checked_add`).

## 10. Web mailer (web-html)

There is no web mailer today. These are requirements for the mail plugin.

The message body is hostile HTML. The web mailer is an Inertia page in our component system, so the policy is mostly about how the body is displayed.

- **WH-10** sanitise on the server with an allowlist sanitiser (a maintained crate such as `ammonia`, version pinned, configuration reviewed), not a denylist: remove `script`, `style` (or keep only through our own safe subset), `iframe`, `frame`, `object`, `embed`, `applet`, `form`, `input`, `button`, `meta`, `link`, `base`, `svg`, `math`, `template`, `audio`, `video`, `source`, `track`, `portal`, event-handler attributes, `srcdoc`, `formaction`, `xlink:href`, `javascript:`, `vbscript:`, `data:` (except `data:image/png|jpeg|gif|webp` after the user allows images), `<a target>` forced to `_blank` with `rel="noopener noreferrer nofollow"`. Test with the OWASP XSS filter evasion corpus (public, CC-licensed; source noted in the test data README), mutation XSS payloads (`<noscript><p title="</noscript><img src=x onerror=...>">`, `<math><mtext><table><mglyph><style><!--</style><img ...>`), unclosed tags, nested forms, UTF-7 and charset sniffing tricks (`+ADw-script+AD4-`), `<a href="  javascript:...">` with leading whitespace, control characters and entities in the scheme, and 1 MB of nested `<div>` (depth bound to 256, output truncated with a notice).
- **WH-11** sandbox: the sanitised HTML is rendered in an `<iframe sandbox>` with `srcdoc` or a separate origin (`mailbody.<host>`, cookieless) with **no** `allow-scripts`, no `allow-same-origin` (so even a sanitiser bypass has no script and no cookies), `allow-popups` only with `allow-popups-to-escape-sandbox` off; a CSP on the body document: `default-src 'none'; img-src data: <proxy only when allowed>; style-src 'unsafe-inline'; font-src 'none'; frame-ancestors <our origin only>`; `Referrer-Policy: no-referrer`; `X-Content-Type-Options: nosniff`. Test: a page-level browser test (the existing frontend test setup, if none then a headless browser run in CI later) loads a message with every payload from WH-10 and asserts that no script ran and no request went to a canary server on loopback.
- **WH-12** remote content off by default: `img src=http(s)`, CSS `url()`, `@import`, `background`, `<link>`, `srcset`, `poster`, `<video>`, fonts, `<img>` in `<picture>`, SVG; tracking pixels; the setting is per sender or per message ("show images") and the images then go through our image proxy (no direct requests from the browser, hides the user's address; the proxy refuses private addresses, loopback, link-local and metadata addresses: SSRF test as in QU-02, and refuses redirects to them, limits size 10 MiB, time 10 s, content type must be image/*, strips cookies and sends no referrer). Test: canary server sees zero requests with images off, one request (from the proxy, with no cookie and no user address) with images on.
- **WH-13** CSS exfiltration and UI redress: with images off, there is no `url()` in the allowed style subset; attribute selectors that leak (`input[value^=a]{background:url(...)}`) need `input` which is stripped; no `position:fixed` and no `z-index` above 0, no `position:absolute` outside the body box (clickjacking overlay faking our UI), `@media`/`@font-face`/`@import` removed, `expression()`, `behavior`, `-moz-binding` removed; `style` attribute allowed properties list only. Test with overlay payloads and assert the computed style in the browser test.
- **WH-20** attachments served from a cookieless separate origin or with `Content-Disposition: attachment`, `nosniff`, `Content-Security-Policy: sandbox; default-src 'none'`; inline preview only for a fixed list (images except SVG, PDF through our renderer, plain text); `.html`, `.svg`, `.xml`, `.xhtml`, `.mht` always download. Test for each type.
- **WH-21** links: show the real target (host in punycode when mixed scripts), warn for text that looks like a URL pointing elsewhere (`<a href="https://evil">https://bank.example</a>`), no auto-navigation, `mailto:` goes to our compose window with `to`, `cc`, `subject`, `body` parsed strictly (see WH-40: header injection through `mailto:`).
- **WH-22** `cid:` handling: `cid:` URLs resolve only to parts of the same message by `Content-ID`, through our server route with the message id and the account check, never to another message or a file path; `cid:` with `../`, with a percent-encoded `/`, an unknown id, 10^5 references to a 10 MB part (render once, cache, bound the total decoded size per page); inline images in `multipart/related` are shown with images off only if they are `cid:` parts of the message itself (they are not remote content).
- **WH-23** plain text view: `text/plain` is escaped, links detected by a simple strict matcher (no catastrophic regex: test a 1 MB line of `http://http://...` for time), format=flowed handled with a limit.
- **WH-24** content that can run in our origin through our own pages: Inertia props with message data are JSON-escaped by the framework; the page must never use `dangerouslySetInnerHTML` outside the one sanitised-body component (an eslint rule or xtask check; add to `cargo xtask verify` if the test reveals a bypass).
- **WH-30** display name and address spoofing: show the address next to a display name that contains `@` or looks like another address; mixed-script domains in punycode; the `From` shown is the same one DMARC evaluated (PA-01, PA-11); "sent on behalf of" when `Sender` differs; a banner "this message failed authentication" for `dmarc=fail` delivered to Junk or kept.
- **WH-31** calendar invitations (iMIP, step 3): the `ORGANIZER` must match the authenticated `From`/DMARC-aligned sender or the invitation is shown as unverified and buttons are disabled; `METHOD:CANCEL` from a non-organizer is ignored; Stalwart 1.2.2 only keeps replies out of Junk when the sender is an authenticated participant of the stored event.
- **WH-40** header injection from the web mailer: every user-controlled value that becomes a header (to, cc, bcc, subject, reply-to, from identity name, attachment file name, `In-Reply-To`/`References` taken from a message the user replies to, custom headers, list-unsubscribe) is checked: CR, LF, NUL, and other C0 controls refused with a validation error (422), never silently stripped for the address fields, stripped for display names; a subject with `%0d%0aBcc: x@evil` as raw CRLF, as ` `, as `\r` alone, as a header split across an RFC 2047 encoded word that decodes to CRLF (`=?utf-8?q?a=0D=0ABcc:_x@y?=`): the built message has one `Subject` and no `Bcc`. The message is built only through `mail-builder` (which encodes), never with string concatenation: assert by test that the final message parsed with `mail-parser` has exactly the headers we intended, for 2000 generated hostile field values. Same rule for the delivery engine (QU-01) and for rules (vacation, forward: Stalwart 1.2.0 strips CR/LF in `vacation`, `enclose`, `notify`).
- **WH-41** reply and forward: quoted content is sanitised again on compose; `Reply-To` and `Mail-Followup-To` obeyed but shown; "reply all" never includes our own addresses and never adds `Bcc` recipients of the original; a read receipt (`Disposition-Notification-To`) is never sent without a user click.
- **WH-42** drafts and autosave: the CSRF token and size limit apply; a draft can never be delivered by a bug in the saving path (assert the queue is empty after 100 autosaves).
- **WH-43** unsubscribe: `List-Unsubscribe-Post` one-click performed server side, only to `https` targets that pass the SSRF checks (QU-02), with a timeout.
- **WH-44** search, labels, rules created in the web use the same validation as IMAP; label and folder names are escaped in UI and in IMAP (IM-05).

## 11. Cross-cutting rules

- **R-1** every loop or allocation driven by input has a limit with a name in one `limits.rs` of the mail crate and a test that crosses it by one. No `Vec::with_capacity(client_number)`, no recursion without a depth argument, no `collect()` of an unbounded stream.
- **R-2** every parser of hostile bytes is fuzzed (PA-10) and runs with a deadline; untrusted *file* parsing (PDF, archives, images, office) runs in the sandboxed child.
- **R-3** every network read has a deadline and every write has a deadline (1.2.0 fixed stalled writers).
- **R-4** an accepted message is durable before the `250`: test by killing the process at each step between "last byte received" and "250 sent" (fault injection hooks in the test build only if the xtask allows; otherwise a test that SIGKILLs a child `mail:serve` process after a `250` is read, restarts it, and counts messages 1000 times, plus one that kills before `250` and asserts zero or one copy, never a lost acknowledged one). The machine-kill variant is a manual release check.
- **R-5** `Authentication-Results`, `Received`, `Return-Path`, `Delivered-To`, `X-Original-To`, `X-Spam-*` and our internal headers are written by us last and removed from inbound input first.
- **R-6** one canonical address normalisation function in the crate, used by RCPT, routing, DMARC, ACL, rules; tests SM-52 and SM-09d run through it.
- **R-7** nothing from a message or a mailbox name is ever part of an SQL string, a file path, a shell command or a log format string.
- **R-8** the process `mail:serve` runs as its own container with few rights, no write access except its spool and blob store, no outbound network except DNS, port 25 and the relay, seccomp default profile, read-only root file system; port 25 listener is not the same process as the web (this follows `docs/mail.md`).
- **R-9** dependency pins: `mail-parser`, `mail-auth`, `smtp-proto`, `imap-codec`, `rustls`, `mail-builder` pinned in `Cargo.lock`, `cargo deny` or `cargo audit` in CI, and a rule "upgrade within 7 days of a security release" because two Stalwart advisories were in those crates.
- **R-10** TLS reports and DMARC reports are read by a person: the admin page shows failures (not step 1).

## 12. Priorities

### 12.1 Must hold for step 1 (local delivery, IMAP, submission; only reachable from the user's network or via submission/IMAP over TLS; port 25 not open to the internet)

Submission and IMAP are already internet-facing the moment a user connects from outside, so most of this is step 1.

1. Never an open relay, never unauthenticated submission: SM-50, SM-51, SM-52, SB-10, SB-11, SB-12, SB-13.
2. Smuggling and framing, even though no outside MTA talks to us yet (clients and web mailers can be hostile): SM-10..SM-19, SM-40..SM-45.
3. TLS rules and no credentials in cleartext: SM-20..SM-26, IM-20, IM-21, IM-03, SM-04, TL-01 for import.
4. Authentication: AU-10..AU-13, AU-20, AU-21, AU-30, AU-31, AU-03, AU-04, AU-05, AU-06, IM-19d.
5. IMAP memory and DoS limits: IM-01, IM-06, IM-30..IM-37, IM-51, IM-52, IM-59, IM-02, IM-58.
6. Mailbox names: IM-05, IM-17, IM-40, IM-41, IM-42, IM-43, IM-07, IM-08.
7. IMAP correctness that real clients need: IM-10..IM-19c, IM-50, IM-53, IM-54, IM-55, IM-56, IM-60, IM-70.
8. Header injection and address validation: WH-40, QU-01, QU-03, PA-01 (the parser side: one `ParsedMessage`, PA-11).
9. Web: WH-10..WH-13, WH-20..WH-24, WH-30, WH-01.
10. Parser limits and fuzz targets in CI: PA-10, PA-12, PA-14, PA-15, R-1, R-2, R-3, R-6, R-7, R-9.
11. Durability: R-4 (process kill), QU-04, SB-14, SB-15.
12. Local queue behaviour: QU-05, QU-11 (DSN to local senders only), SM-09c, SM-09d, MI-01, MI-02.

### 12.2 Must hold before receiving from the internet (step 2)

1. Everything in 12.1 on port 25 with the "unauthenticated" rows of SM-50 and the limits table 1.1 for smtp-in; abuse ban and connection caps: SM-06, SM-24, IM-59 equivalents for smtp-in.
2. Sender authentication and policy: PA-01 (all variants of 6.4), SM-05, DK-01..DK-07, SP-01, SP-02, DM-01..DM-05, AR-01, AR-02, SM-53, SM-54.
3. No backscatter, no enumeration beyond RCPT: QU-10, QU-11, QU-12, SM-55, SM-56, SM-57.
4. Outbound transport security: MT-01..MT-06, TL-01, QU-02 (SSRF), QU-07, SM-09b outbound part, own DNS records published and checked (guided setup).
5. Report handling bounded: SM-02, SM-03, PA-13, DM-05, MT-05.
6. Sandboxed extraction for every file type that is parsed for search or preview: PA-02, PA-13.
7. Rate limits per account, per address, per source with persistence: SB-14, AU-34, AU-33 audit.
8. Hardening of the process and container: R-8, R-5; nightly fuzzing running for at least two weeks with no open crash; differential test against another DKIM/SPF/DMARC implementation (DK-01).
9. Manual release checks: interoperability with Thunderbird, Apple Mail (macOS and iOS), Outlook (classic and new), Android clients, plus mail exchange with at least three large providers using a throw-away domain; and the outside security review (docs/mail.md).

### 12.3 After step 2 (steps 3 to 5)

iMIP verification WH-31; Sieve and rule-engine limits (quadratic `:matches`, CR/LF in generated headers, redirect loops and hop limits, Stalwart 1.3.0, 1.2.0); spam and malware engines; shared mailbox ACL fuzzing; MAPI/EWS/ActiveSync if chosen: the permission checks on moves from shared folders (Stalwart 1.3.0).

## 13. Decisions of the owner, 2026-12-16

1. Bare LF and bare CR in message data are rejected on port 25 and on submission, never normalised.
2. DKIM signatures with `l=` are verified strictly as in DK-03: content after the signed length fails alignment.
3. The account password never works for IMAP and SMTP, also without a second factor: mail programs use app passwords or OAuth only.
4. Security updates of the parser crates (`mail-parser`, `mail-auth`, `smtp-proto`, `mail-send`, `imap-codec`, `rustls`) ship within 7 days of the advisory (R-9).
5. Code is ported only from permissively licensed sources, so a.cloud stays AGPL-3.0-or-later. The server crates of Stalwart (AGPL-3.0-only or LicenseRef-SEL) remain a model for behaviour and for this threat list, never a source of code. Code may be ported, with attribution in `NOTICE`, from mox (github.com/mjl-/mox, MIT; its Go standard library copies under BSD-3 and the Public Suffix List under MPL-2.0 are not ported), from Stalwart's permissive crates (`mail-parser`, `mail-auth`, `smtp-proto`, `mail-send`, `mail-builder`; Apache-2.0 or MIT, used as dependencies) and from `imap-codec` and `imap-next` (MIT or Apache-2.0). Every ported file names its source file and commit in `docs/mail.md`.
6. IMAP commands keep our own parser. `imap-codec` 2.0.0-alpha.10 was assessed and cannot enforce our limits before allocation (literal, argument and token budgets per command), lacks ESEARCH, LIST-EXTENDED and MULTIAPPEND, and caps search nesting at 8; patching an alpha would add more own code, not less. `imap-codec` stays the strict checker of our responses in the tests, the fuzz targets stay, and the protocol tests of mox `imapserver/` are ported into our suite.
