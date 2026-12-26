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
| `notifications` | Notices for people who may see the referenced resource. A notice names at least one. An app tells at most 50,000 people an hour, each notice to each person counts, on each server |
| `search` | Index entries with a resource reference. Results are filtered by live rights |
| `http` | Outbound requests to hosts named in the grant. Private addresses are refused after name resolution. A request on its way ends when the right to its host is withdrawn |
| `config` | Settings the plugin declares and an operator edits |
| `log` | Bounded, structured log lines |

## The relational store

Applications such as Projects need joins, constraints and transactions. A key value interface would push that work into every plugin and make it slow and wrong. So a plugin gets a schema of its own in PostgreSQL.

**Isolation is a login, not a switched role.** Each pair of plugin and tenant has its own PostgreSQL login role with a generated password that only the host knows, stored sealed, and connections of its own. `SET ROLE` on a shared connection is not enough: the guest could send `RESET ROLE` or call `set_config('role', …)` and act as the owner of all data. A session that logged in as that role has nothing to go back to.

- The role owns nothing. It may use its schema and read and write its tables. It has no right on any other schema, cannot create objects, and is not a member of another role.
- `search_path` holds only the schema of the plugin.
- The number of connections, statement time, lock time, idle time in a transaction, temporary space and total size are limited per plugin.

**Statements are parsed before they are sent.** The host accepts one statement of the kinds `SELECT`, `INSERT`, `UPDATE`, `DELETE` and `MERGE` with typed parameters. It refuses everything else, among it `NOTIFY`, `COPY`, `SET`, `DO`, `CALL` and `LISTEN`. Functions come from an allowlist, so `pg_notify`, advisory locks, `set_config`, `pg_sleep`, file functions and `dblink` cannot be reached. The parser is a second wall. The login role has to hold without it, and tests prove each wall alone.

**Tenant rows are separated by the database.** Every table of a plugin has `tenant text NOT NULL`, and row level security compares it with `acloud_plugin_host.tenant()`, which looks up `session_user` in a table that only the host writes. A session cannot change its `session_user`, so this holds without the parser. The role is not the owner of the tables and row level security is forced.

Three other constructions were set aside. A custom setting that the host sets for the transaction can be overwritten by any session with `set_config`, so it holds only while the parser holds. A token signed by the host and checked by a `SECURITY DEFINER` function needs a key and a signature check inside the database and a guard against replay. A host-written table keyed by backend and transaction needs a write before every transaction. The cost of one login per tenant is that roles and pools grow with plugins times tenants.

**Transactions belong to the invocation.** `begin`, `commit` and `rollback` act on one transaction per invocation. It is rolled back when the invocation ends, fails, is cancelled or runs out of budget. While it is open the plugin cannot call another plugin, so no database lock waits for foreign code.

**Schema changes are part of the signed package.** Migrations are numbered files. The host applies them as a separate owner role of the plugin schema, in one transaction, before the activation switches the generation, and only creates or changes objects inside that schema. Migrations have to stay readable for the previous version, so that a rollback needs no reverse migration. A package that removes something does so one version later.

**Some ids belong to a.cloud.** A plugin cannot call itself `platform`, `acloud`, `core`, `system`, `files`, `people`, `ai`, `admin`, `account` or `home`.

**Removing a plugin keeps its data.** Deleting data is a separate, confirmed action. A switched-off app sends nothing, its mail waits and goes when it is on again. A removed app sends nothing and its queued search work waits; installed again, mail that fell due meanwhile is not sent afterwards. Backup and restore include plugin schemas and roles. Two limits hold in 0.7: a single call that outlives removing an app, deleting its data and installing the same id from another publisher can still write rows that publisher reads, because a write carries the app's id and not its publisher or generation, and if a server stops between removing an app and deleting its data, the app stays listed with "Delete data" until an administrator chooses it again.

## State

Step 1 is implemented and served by the server: `identity`, `authorization`, `sql`, `config` and `log`. The runtime serves them through `PlatformProvider` (`crates/runtime/src/platform`), the logic is in `crates/core/src/capabilities`, the WIT files and the adapter are in `crates/platform`, the wiring is in `server/src/services/component_runtime`.

How to use it:

- WIT: `crates/platform/wit`. All files declare `package acloud:platform@1.0.0`. A guest reads the directory as one package.
- The embedder maps `Caller`: scope is the component scope, tenant is the tenant, `Identity::User` is the decimal user id. `GenerationId::numbered` carries the generation number.
- A grant is the capability `acloud:platform/<name>` without version, declared in `capabilities.scopes` of the manifest. Staging refuses a platform import that is not listed there.
- Settings are declared in the manifest as `config.instance.<name>.type` (`text`, `integer`, `boolean`) with an optional `default`, `required`, `choices`, and `name`, `hint` and `example` per language. An administrator enters them on the page of the app, `PUT /admin/plugins/{id}/component-settings` writes them together. `secret` settings are refused and never listed.
- Migrations are the files `migrations/<number>_<name>.sql` of the package, covered by its signature. The activation plan lists the ones that are waiting. The server applies them before it commits the generation.
- A failed migration commits no generation and the previous one keeps serving. Each plugin migrates in its own transaction, so plugins migrated before the failing one keep their new schema. The same holds when the commit fails after the migrations.
- A migration must leave the running version working, because both run side by side during an update. Allowed are new tables, new columns that may stay empty or have a default, indexes that are not unique, and changes of rows. Anything else on a table that already exists (drop, rename, change of type, new constraint) is refused with the number of the migration while the plugin is in use. Two ways out: release a version first that no longer uses the old part and declare `database.compatible_from` with its last migration, or switch the plugin off for the update. The check reads the statements; it cannot see that changed rows mean something else to the old version.
- A rollback never reverts a schema. A version that knows fewer migrations than the database has is refused unless the manifest of the last applied package says `database.compatible_from = <number>` and the version reaches that number. Without the declaration only the newest schema level is accepted.
- Manifests declare the kinds of resources under `[[resources]]` with `kind`, `actions` and optional `to_see` and `roles`. Only declared kinds can be registered and only declared actions granted. Seeing a thing is one action, `view` or the one `to_see` names: search, notices, change notices, lists and live rooms show a thing only to who may do it, and a package with a kind that has neither is refused.
- `register` makes a personal resource with one owner. `register-shared` makes a resource without owner from initial members. A shared resource always keeps a member who may share it: a change that would remove the last one is a `conflict`, also when two happen at once.
- `share`, `grants` and `revoke` need the `share` action. Everybody may grant only actions they hold at that moment, directly or through a group (the owner holds all), and may change or revoke only a share whose actions they all hold. Reducing or revoking the own share is allowed. A refusal is `denied`.
- Deny rules of IAM apply to plugin resources, to owners too. Their actions are named `plugin:<plugin>:<kind>:<action>`, and a rule may be limited to one resource. Allow rules cannot grant plugin rights. Explorer and simulator list the kinds and actions of active plugins.
- `accessible` lists the caller's resources of an own kind in pages of at most 1000, `allowed` says which of at most 100 people may do an action, `people` names everyone who may, 200 a page. All decide like `check`, see [access](access.md).
- Removing an account or a group removes its shares, without the manager guard. A shared resource can end up without anybody who may share it, and a personal resource without owner. An administrator can name a new manager for such a shared resource.
- A database connection of a plugin is closed once one exchange sends more than eight times the result limit plus 1 MiB, so neither a huge row nor a huge error message is held by the server. PostgreSQL still builds the value, bounded by its 1 GiB per value, the statement timeout and the number of connections.
- `SecretVault` is implemented by the embedder with the application key.

Migrations of a plugin may create and alter tables and indexes and change rows. Every table needs `tenant`, every unique key and foreign key includes it. Sequences come from identity columns. Functions, types, views, triggers, rules and own policies are refused.

### The login of the server

`ServerLogin` (`crates/core/src/server_login.rs`) derives a role name from the database and a password from `APP_KEY`. Every start gives that role the rights on rows of the schemas `public` and `laravel` and on `acloud_plugin_host.put`, nothing else.

| Login | Used for |
| --- | --- |
| `Cloud::db` and the default connection of the framework | Every request, job and listener |
| `Cloud::owner` and the connection `owner` of the framework | Migrations, creating and removing the store of a plugin, backup and restore |

The server's own login cannot read a table of a plugin, take over a role, create or change tables, or switch off triggers. It protects against a wrong or injected statement, not against somebody who controls the process, because `DATABASE_URL` and `APP_KEY` are in its memory.

Its password comes from `APP_KEY`. A server or command started with another key is refused while a server uses the login, because it would lock the running one out. Once nobody uses it, the new key takes over.

If the login in `DATABASE_URL` is not an administrator of PostgreSQL, the server runs, but plugins cannot store data. The health page says so and what to do: name an administrator login and restart. The start then also closes the functions below to the public.

Not covered:

- With the parser switched off a login role can still send `NOTIFY`, change its own password and session limits, and read catalog metadata including the names of other schemas. It cannot read their rows.
- A login role may connect to other databases of the cluster with its password, which never leaves the host.
- The byte limit on connections was tested over TCP without TLS.
- Numeric and array parameters are not supported. Results of other types than the listed ones have to be cast.
- `identity` has no pictures and no language.
- Without a database superuser nobody can remove the public rights on large object, advisory lock, sleep and notify functions, so creating the login of a plugin fails.
- Password authentication was not tested, the test cluster trusts local connections.

## Order

1. `identity`, `authorization`, `sql`, `config`, `log`, because Projects cannot start without them
2. `events`, `notifications`, `search`, `jobs`, `blobs`, `files`
3. `http`, `secrets`
