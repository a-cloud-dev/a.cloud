# Platform capabilities

This page fixes the design of the interfaces a plugin may import from the platform. It is a target. The state column in [architecture.md](architecture.md) says what exists.

## Rules for every capability

- The package is `acloud:platform`, each interface has its own version. A plugin declares the interfaces in its signed package, an operator grants them. An import without a grant fails the activation.
- Every call is authorized live with the invocation context of the host: user or service, tenant, zone, plugin, digest and generation. The guest never names its own identity, tenant or plugin.
- Only plain values cross. State that has to live longer than one function call, such as a transaction, belongs to the invocation on the host side and ends with it.
- Every call spends from the budget of the call chain: time, fuel, bytes and number of calls. Errors are typed and carry no internal detail.
- Calls are audited with plugin, user, interface, function, result and duration. Values and statements are not written to the audit.
- An interface contains nothing that belongs to one application. If only Projects needs it, it belongs to Projects.

## Interfaces

| Interface | Offers |
| --- | --- |
| `identity` | The current actor, and names and pictures of people the actor may see |
| `authorization` | Whether the actor may do an action on a generic resource reference, and shares of resources the plugin owns |
| `sql` | The relational store of the plugin, see below |
| `blobs` | Content of the plugin by key, streamed in bounded chunks |
| `files` | Files of the actor through the rights of the actor, by reference |
| `secrets` | Named secrets of the plugin, readable by the host for outbound requests, not returned to the guest |
| `events` | Publish and subscribe to namespaced events with durable delivery |
| `jobs` | Durable and scheduled calls of exports of the same plugin, as a service identity with explicit grants |
| `notifications` | Notices for people who may see the referenced resource |
| `search` | Index entries with a resource reference. Results are filtered by live rights |
| `http` | Outbound requests to hosts named in the grant. Private addresses are refused after name resolution |
| `config` | Settings the plugin declares and an operator edits |
| `log` | Bounded, structured log lines |

## The relational store

Applications such as Projects need joins, constraints and transactions. A key value interface would push that work into every plugin and make it slow and wrong. So a plugin gets a schema of its own in PostgreSQL.

**Isolation is a login, not a switched role.** Each plugin has its own PostgreSQL login role with a generated password that only the host knows, and connections of its own. `SET ROLE` on a shared connection is not enough: the guest could send `RESET ROLE` or call `set_config('role', …)` and act as the owner of all data. A session that logged in as the plugin has nothing to go back to.

- The role owns nothing. It may use its schema and read and write its tables. It has no right on any other schema, cannot create objects, and is not a member of another role.
- `search_path` holds only the schema of the plugin.
- The number of connections, statement time, lock time, idle time in a transaction, temporary space and total size are limited per plugin.

**Statements are parsed before they are sent.** The host accepts one statement of the kinds `SELECT`, `INSERT`, `UPDATE`, `DELETE` and `MERGE` with typed parameters. It refuses everything else, among it `NOTIFY`, `COPY`, `SET`, `DO`, `CALL` and `LISTEN`. Functions come from an allowlist, so `pg_notify`, advisory locks, `set_config`, `pg_sleep`, file functions and `dblink` cannot be reached. The parser is a second wall. The login role has to hold without it, and tests prove each wall alone.

**Tenant rows are separated by the database.** Every table of a plugin carries the tenant, and row level security compares it with a value the host sets for the transaction. The guest cannot change it, because `SET` and `set_config` are refused. The role is not the owner of the tables and row level security is forced.

**Transactions belong to the invocation.** `begin`, `commit` and `rollback` act on one transaction per invocation. It is rolled back when the invocation ends, fails, is cancelled or runs out of budget. While it is open the plugin cannot call another plugin, so no database lock waits for foreign code.

**Schema changes are part of the signed package.** Migrations are numbered files. The host applies them as a separate owner role of the plugin schema, in one transaction, before the activation switches the generation, and only creates or changes objects inside that schema. Migrations have to stay readable for the previous version, so that a rollback needs no reverse migration. A package that removes something does so one version later.

**Removing a plugin keeps its data.** Deleting data is a separate, confirmed action. Backup and restore include plugin schemas and roles.

## Order

1. `identity`, `authorization`, `sql`, `config`, `log`, because Projects cannot start without them
2. `events`, `notifications`, `search`, `jobs`, `blobs`, `files`
3. `http`, `secrets`
