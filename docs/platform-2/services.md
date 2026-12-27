# General services for plugins

Status: `notifications`, `search`, `events`, `jobs`, `blobs`, `live`, `directory`, `secrets`, `http-client` and `files` are built. The second version of `http` ingress is not. The exact interfaces are in [interfaces](interfaces/README.md). Order and rules for the interfaces that follow `identity`, `authorization`, `sql`, `config` and `log`.

| Interface | Serves | Decisions |
| --- | --- | --- |
| `http` ingress, second version | Uploads, downloads, public pages | Bodies above 256 KiB arrive as a blob. Public routes are named in the manifest and approved; their calls are anonymous, limited and never reach files or other personal data |
| `blobs` | Attachments, imports, large values | A reference is valid only for the plugin and call that obtained it, or while the plugin keeps it. Keeping counts, so backup and quota cover blobs of every plugin |
| `files` | Attach from and save to Drive | Always with the rights of the current user |
| `events` | Search, reminders, repair after downtime | Durable. An event published inside a transaction exists only if it commits. Delivered at least once, in order per subject, with a cursor per subscriber. Carries ids, never content |
| `jobs` | Imports, reminders, feeds | Schedules in the manifest, one runner across all nodes, retries, service identity |
| `notifications` | Bell | The core applies the recipient's settings. A plugin may notify only people who can see the resource |
| `search` | Entries of plugins | Hits are checked against live rights before they are shown |
| `live` | Open pages | Says that something changed, never what |
| `http` client | Feeds, integrations | Hosts named in the grant. Private networks are refused after name resolution and on every redirect |
| `secrets` | Keys for integrations | Can be set and used, never read back |
| `directory` | Names of people and groups | See access.md |
| `serve` | Programs that sign in by app password: WebDAV, sync, git | See below |

Contributions to the shell, such as navigation, widgets, search links and tools for assistants, are declared in the manifest and answered by the plugin. The shell does not know who contributes.

## Paths of the server

An app may answer a path of the server itself (`acloud:serve`), with every method.

- The manifest names each path under `[[serves]]` with a name an administrator reads. Each is approved on its own, none by default.
- An app can take `/{its id}`, `/remote.php/dav/{word}` and `/.well-known/{word}`. What the core serves cannot be taken; `cargo xtask verify` keeps that list equal to the routes. A path or a principal property another app holds is refused at install.
- A path is decoded and normalised once. `..`, empty parts and encoded slashes reach no app.
- Sign-in is by app password only, never the account password, with the throttle of the server. Cookies and browser sessions count nothing. The app sees neither `Authorization` nor cookies. Rights, zones and audit are those of any call.
- `Destination` reaches the app only for this server and inside the same claimed path.
- The server answers with `Content-Security-Policy: sandbox; default-src 'none'`, `nosniff` and `Cross-Origin-Resource-Policy: same-origin`, and passes only a short list of headers on. Script types become `application/octet-stream`. A browser that loads an address as script, style, worker or frame, or from another site, is refused. `Location` passes only when it is a path of the same app.
- `post = true` adds `POST` to the `Allow` header of a path under `/remote.php/dav/`, for apps that answer it there. A `POST` itself reaches the app either way.
- `redirect` forwards a path to the app's own path or to `/remote.php/dav/`, without sign-in.
- Request bodies are as large as uploads. Above 4 MiB they arrive as a blob. An answer is at most 8 MiB, larger ones are a blob: one made in this call, sent and then dropped, or one the app keeps. The same holds for the routes of an app under `/plugins/{id}/api`. An answer may name only a blob made in this call or kept, not the upload of its own request; anything else is a 502 and a line in the app's log. A page names only kept blobs, because the browser asks for them later. One person has at most 8 requests to apps running at once, the server 32; a body has 10 minutes to arrive and at least 16 KiB of it every 10 seconds. With half of the 32 places taken, one person gets 4. One app gets at most half: 16 of the 32 places, 128 of the 256 that wait, and 256 MiB of the 512 MiB that calls have beside the parts, together with the apps it calls. Above it an app is told that the server is busy, other apps go on.
- A client that leaves releases its upload at once. Uploads still arriving count against what may wait.
- A request without sign-in is answered from a table of the served paths that is at most 3 seconds old; with sign-in the table is read anew.
- Discovery stays with the core. The principal lists the properties apps declare under `[[dav.principal]]`, for people who may use the app; `{user}` is the user name in a path. `mailto:{email}` is the confirmed address and is left out for a person without one, `principal:principals/users/{account}` is the own account and always there. A property without any address left is left out. `[dav] compliance` adds words to the `DAV` header.

## Combinations

Reading all files and sending to the internet are each reasonable and together a way to copy a company's files. The administrator sees such combinations named as one risk before approving. A grant for personal data and a grant for free internet access are approved separately, never in one click.

## For the performance run

Every statement of a plugin outside a transaction, and every `begin`, first asks the pool of the core which store belongs to the plugin and whether its publisher is still the same (`schema_of` in `crates/store/src/pool.rs`). That is one round trip per statement, and a full pool of the core slows plugins with it. The store of an installed app changes only with a generation, so the answer can live as long as the generation. What must not get lost: a change of the publisher and a removal close the store at once on every node. Before and after are measured with `platform_sql connections::how_long_writers_wait`.
