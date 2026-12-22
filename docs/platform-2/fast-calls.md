# Fast calls between plugins

A call from one plugin to another should cost so little that nobody designs around it. It still crosses a sandbox: memory is separate, values are copied once, and the right to call is checked every time. This page says how that check and that copy become cheap. All numbers below are goals until the state table says they were measured.

## Where the time goes today

| Step | Today | Problem |
| --- | --- | --- |
| Check the right to call | At least two SQL queries per hop | Dominates everything else |
| Prepare the provider | A fresh store per hop | Repeated for every call of one request |
| Move values | Every byte of a list becomes a separate value of 32 bytes | Files and large results |
| Audit | A record per hop | Must not block the call |

## Goals

| Case | Goal |
| --- | --- |
| Hop with small values, provider already used in this request | 2 µs median |
| Hop with small values, first use in this request | 15 µs median |
| Moving 1 MiB of bytes | At most twice the time of two plain memory copies |
| SQL queries for the right to call, per hop | 0 |
| Time until a revocation is effective everywhere | Before the request that revoked it returns |

## Rights in memory, never stale

Each node holds an immutable snapshot of everything a check needs: active generation, bindings, grants, approvals, revoked edges, trust, zones, switched-off apps and disabled accounts. A check reads one atomic pointer and does a few lookups.

A cache must not delay a revocation. Therefore:

1. Every change of a right raises a revision in the same transaction as the change.
2. The node that made the change installs the new snapshot before it answers the administrator.
3. Other nodes hold a short lease on their snapshot. A change is reported as done when every node has confirmed the new revision or its lease has run out.
4. A node that cannot renew its lease, or lost its notification channel, stops using the snapshot and asks the database. If that fails too, the call is denied.
5. Changes made past the application, directly in the database, raise the revision by trigger.

The check runs on every hop, also on the second call to the same provider. Only its cost changes.

## One provider instance per request

Within one request the same provider, digest, caller and tenant may keep its instance and be called again. It ends with the request. Instances are never shared between requests, users or tenants, so no guest state can leak. A trap ends the instance. A provider that is already on the call stack is refused as before.

## Values

- Lists of bytes and numbers are copied as one block from memory to memory, with bounds checked once.
- The path for a function is prepared at activation, from the types of both components: no name lookup and no type inspection per call.
- Limits on size, fuel, time and depth stay.

Linking components directly inside one store is the comparison to beat. It is used only if a prototype keeps the check on every call, separate limits per plugin and contained traps. Otherwise the broker stays the only path.

## Interface rules

- One interface per purpose, versioned, small. No interface that takes a name of an operation and JSON.
- Typed records and variants. Expected failures are a typed `error`, never a trap and never a text to parse.
- Batches and pages where a caller would loop: `get-many(ids)`, `list(cursor, limit)`.
- The caller never passes identity, tenant or rights. They come from the invocation.
- Changes take the version the caller has seen and return a conflict instead of overwriting.
- Large content travels as a reference to a blob, not through three plugins.
- Every function documents its limits. The SDK generates bindings, so a call reads like a normal function call.

## Working with another plugin's data

A plugin never reads or writes the tables of another plugin. Writing there would skip its checks, history and notifications, and every schema change would break its neighbours.

| Need | Way |
| --- | --- |
| Read or change something of another plugin | One call for many entries: `get-many(ids)` |
| Show, filter or sort foreign data all the time | An own small copy, kept current by events |
| React to a change elsewhere | An event, stored in the same transaction as the change and delivered until it arrives |

A change in two plugins is therefore not one transaction: the second follows shortly after the first.

A shared read-only view, joined inside the database and filtered by the rights of the reader, is not planned. It is considered only if a measurement with Projects or Calendar shows that batches and events are not enough.

## Proof

A benchmark compares a hop with a native function call, a direct component link and the broker, idle and under load, with p50 and p99. Tests revoke a right between two calls of one request, on another node, with a cut notification channel and with an expired lease. A regression of more than 20 % fails the local check.

## State

| Part | State |
| --- | --- |
| Rights in memory with revision and lease | Not implemented |
| Provider instance per request | Not implemented |
| Block copy of lists | Not implemented |
| Comparison benchmark | Not implemented |
