# Outside services: webhooks and servers an administrator adds

Both are general pieces of the platform (`crates/platform/src/webhooks` and `servers`); no line of them knows a field.

## A. Webhook: an outside service reports to one plugin

```toml
[webhooks.git]
title = { en = "Hear about pushes", de = "Von Pushes erfahren" }
signature = { scheme = "hmac-sha256", header = "X-Hub-Signature-256", prefix = "sha256=" }
```

```rust
let hook = webhooks::open("git", project.id)?;
webhooks::set_secret("git", project.id, given)?;
webhooks::close("git", project.id)?;

#[acloud::webhooks]
mod outside {
    #[webhook]
    fn git(about: Id, push: Push) -> Result<()> { .. }
}
```

Closing a hook, opening it again or setting its secret drops the reports still waiting for it. `hook.url` and `hook.secret` are shown once. `set_secret` is for services that hand out the secret.

- Schemes, checked by the platform, none means unchecked: `hmac-sha256` over the body, `timestamped-hmac-sha256`, `jwt-hs256` with a hash of the body, `token` in a header.
- Address: `POST <APP_URL>/hooks/{plugin}/{random key}`.
- Order: unknown key 404 without reading the body, size (1 MiB), rate, signature over the raw bytes, repeat, parse. Answer 202 at once; the handler runs like a job (no person, at least once, retried). The plugin cannot write the answer.
- Repeats are dropped only for signed schemes (hash of the signed bytes, kept 90 days; after that a sender without a time in its signature can be replayed; timestamped schemes also refuse older than 5 minutes). `repeats = "deliver"` for a sender whose bodies can be equal. `token` always delivers: nothing to protect.
- The address is on the host of `APP_URL`. A sender on the same machine needs that name or a subdomain of it.

## B. Servers an administrator adds

```toml
[servers.requests]
why = { en = "Sends your web requests to your own server", de = "Schickt Webanfragen an euren Server" }
many = true
```

```rust
let all = servers::list("requests")?;
let Some(server) = all.first() else { return setup_hint() };
secrets::set_for("key", typed, server)?;
fetch::post(server.url("/run")).bearer("key").send()?;
let token = secrets::sign_jwt("ticket_key", &claims)?;
```

- The administrator enters https host and port on the plugin's page and approves, optionally "in my network" and an own CA. No function of a plugin adds or changes an entry. `list` gives the entered servers: one at most, or several with `many`.
- Secrets are bound to the entry's host and port (`host`, or `host:port` for a port other than 443); a changed entry removes them, and a redirect to another host or port drops them. `sign_jwt` is HS256 with a key named under `[signing]`, which is never sent as it is, and needs an expiry of at most 6 hours.
- https always, the certificate must match the entered host (own CA if given). Public addresses only, unless ticked; then private ones are allowed at every connection. Loopback, link-local and cloud metadata never. The check is made on the address connected to. A redirect is checked like every hop of `fetch`: the exception holds for the entry's host only, and keys are left out on another host.
- The person's browser reaching such a server is not part of this.

## Withdrawal

Plugin off, removed, or the right taken away: the address answers 404 at once and the server is refused at once, both with tests.

## What a hostile caller or plugin can try

| Try | Answer |
| --- | --- |
| Guess an address, forge a body | random key of 26 characters, one 404 for all; constant-time compare, 32-byte secret, HS256 only |
| Send again | dropped for signed schemes; after 90 days a body without time comes through, handlers must cope |
| Flood, slow or huge body | limits per sender before the body, a limit per hook for signed reports and a smaller one for wrong signatures, at most 100 waiting per hook and 1000 per plugin, then 429; time limit |
| Report from outside the network zone of the app | answered like an unknown address |
| Slow, large answers fill the node | at most 64 MiB of answers being read per app and node |
| Skip the check, serve a page | no such scheme; no answer of its own |
| Reach into the network | one host and port per entry, the administrator sees what it resolves to and a warning when private |
| Carry data out | the approval names both: reads from your server and can send elsewhere |
| Send a secret elsewhere | bound to the host and port, on a connection also to the entry under `[connects]` |

## Open with "no pinned address"

The certificate binds the name, so a changed DNS answer alone gets nothing. One gap remains for a ticked entry: an own CA that also signs other internal names lets only the entered name pass, but whoever controls that name's DNS can point it at any internal address: the TLS handshake then reaches it (a port probe) before it fails. No request or secret is sent.

The exception holds for this entry only: its connections are not reused for `[fetch] hosts`, which stay public.
