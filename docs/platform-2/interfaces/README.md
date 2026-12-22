# Interfaces of the services

Status: contract fixed for version 1.0.0, not implemented. These files replace the table in [services.md](../services.md) as soon as a service is built and move to `crates/platform/wit`.

## Rules for every interface

- All interfaces share `types.error`. `denied`, `not-found` and `unavailable` carry no text, so they tell a plugin nothing about other people's data. The five existing interfaces change to it in one step.
- Ids are opaque text, times are microseconds since 1970 in UTC, structured values are JSON text checked against a size limit.
- Lists are pages with `after` and `limit`, never everything.
- Nothing names the acting person, the plugin or the tenant. The platform knows them from the call; a plugin cannot claim them.
- Every function is allowed only with its grant and is checked against live rights on each call.
- Changes made inside a database transaction of the plugin (`events`, `jobs`, `notifications`, `search`, `live`) take effect when it commits and not at all when it is rolled back.

## Decisions

| Interface | Decision |
| --- | --- |
| `blobs` | A finished upload is valid for this call. `keep` makes it permanent and counts it, `release` gives it back. Ids of other plugins are `not-found` |
| `files` | Always the rights of the current person, so jobs without a person get `denied`. `create` and `replace` take the id of a blob. A changed `version` is a `conflict` |
| `events` | Carry the name and what they are about, never content. The subscriber asks the owner, who checks the rights. Subscriptions stand in the manifest, not in code |
| `event-handler`, `job-handler` | An error text means try again later, with growing pauses, then it is shown to the administrator. Handlers can run twice and must cope with it |
| `jobs` | A `key` makes a job unique: the same key replaces the waiting one. Schedules stand in the manifest and call the same handler with empty input |
| `notifications` | `kind` points to texts in the manifest, one per language; `arguments` fill the gaps. The platform drops recipients who may not see `about` and returns how many remain |
| `search` | `about` decides who may find an entry. After an index is lost, the platform reads everything again through `search-source` |
| `live` | Says that something changed. Open pages load again with their own rights |
| `http-client` | Hosts stand in the grant. A header can name a secret, its value never reaches the plugin. Large answers arrive as a blob |
| `secrets` | Can be set, used and removed, never read |
| `directory` | Finds only people and groups the current person may see |
| `acloud:page` | `input` and `props` are JSON. `only` names the props an Inertia partial reload asks for. The platform makes the Inertia answer, a plugin never writes its headers |
| Uploads and downloads over HTTP | `acloud:http@1.1.0` adds `blob` as a second kind of body to request and response |
