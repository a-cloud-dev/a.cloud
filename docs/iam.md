# Central permissions (IAM)

One place where an administrator understands and controls who may do what, in every app: the rules apply on top of what people share.

The engine is `crates/people/src/rules` (`Iam`, re-exported by `crates/core/src/iam/`), the types are in `crates/api/src/iam.rs`, the endpoints are `/admin/iam/*` and the page is Administration, Permissions (`GET /admin/permissions`).

## Principle

Core is the single source of truth. A handler never works out access itself. It asks core, core asks
`Iam`. The grants stay where they live (shares, team folders, plugin resources) because they
are data people edit. `Iam` turns a grant into a role, a role into actions, and then applies the rules on top.

## 1. Inventory of decisions

Status: **iam** goes through `Iam`. **open** is not decided by `Iam`.

| App | Decision | Where | Status |
| --- | --- | --- | --- |
| site | Administrator flag (`users.is_admin`) | `server/src/http/middleware/admin_only.rs` | iam (site role `admin`, `iam.manage`); the `/admin` middleware stays as the HTTP gate |
| site | First administrator only while no user exists | `crates/people/src/users.rs` `create_first_admin` | open, bootstrap, not a permission |
| site | OCS admin only | `crates/nextcloud/src/handlers/groupfolders.rs`, `crates/nextcloud/src/handlers/user.rs` | open |
| files | Permission bits READ, UPDATE, CREATE, DELETE, SHARE on a node, effective rights from ownership, shares and team folders | `crates/files/src/entry.rs` | iam for every locked write path (`held::load` in `crates/files`), and in every read of `crates/files` that returns entries (`seen::lensed`): the entry's permission bits are what the rules leave, so buttons the rules forbid do not show |
| files | Move, copy and trash need rights on both sides | `crates/files/src/write/relocate.rs`, `crates/files/src/trash.rs` | iam (`held::load`, then `Held::require` on each side) |
| files | A share cannot exceed the permissions its creator holds | `crates/files/src/shares/write.rs`, `shares/ending.rs` | iam: the ceiling is what the grant holds and the rules leave, and sharing needs READ |
| files | Create a public link, and open one | `crates/files/src/shares/policy.rs` `require_link`, `shares/link.rs` `open` | iam (`files.share.link`). Opening evaluates the link's creator, so a rule that turns external sharing off, or bars a guest group, also closes the links that already exist (they answer not found) |
| files | Share with another server (OCS share types 6 and 9) | `crates/nextcloud/src/handlers/shares.rs` | iam (`files.share.federated`). No federation transport exists yet, so the rule only decides between 403 and the unknown-type answer |
| files | Team folders: access is shares to groups, so it is the file bits above; purge needs the team folder to be deleted first | `crates/files/src/teams.rs` | iam through the file bits; the purge condition is a lifecycle rule, not a permission |
| files | Locks held by someone else | `crates/files/src/locks.rs` | open, not a permission |
| plugins | Resources of a plugin: owner, shares, rules | `crates/rights/src/` | iam, see `docs/platform-2/access.md` |

## 2. Model

**Principals.** A user or a group. A person acts with their own id. Group membership comes from
`group_members`. Rules may name a user or a group; grants keep naming both as before.

**Resources.** `kind` and `id`:

| Kind | App | Notes |
| --- | --- | --- |
| `system` | site | The whole cloud. Holds site-wide actions such as creating links and managing rules |
| `node` | files | One file or folder. A rule applies to the app, not to one node |
| `plugin` | plugins | A resource of a kind that a plugin declares in its manifest |

A kind belongs to exactly one **ladder**: the ordered roles of its app.

**Actions.** A dotted id per app, for example `files.share.link`, `files.node.read`,
`iam.manage`; actions of a plugin are `plugin:<plugin>:<kind>:<action>`. The
built-in list is `iam::catalogue::ACTIONS` (`crates/people/src/rules/catalogue`), each with a plain sentence for the dashboard.
`grantable = false` marks actions a rule may never give out (`iam.manage`).

**Roles.** A role is a bundle of actions at one level of a ladder. They are built in, per app:

| Ladder | Roles (low to high) |
| --- | --- |
| site | `user`, `admin` |
| files | `viewer`, `editor`, `full` (named from the permission bits; the bits themselves decide) |

A person holds a role on a resource because a grant says so; the grant tables are unchanged. Custom roles
do not exist; the catalogue is code so the dashboard can explain it and a rule cannot
change it.

**Rules.** Stored in `iam_rules`, edited by site administrators only:

| Field | Meaning |
| --- | --- |
| effect | `allow` or `deny` |
| actions | One to 32 actions of one app |
| principal | Everyone, or one user, or one group |
| scope | Everything of that app, or one resource of a plugin |
| condition | `always`, or `role_below(role)`: the person's role on the resource is lower than `role` (deny rules on actions of the core only, not on those of a plugin) |
| enabled | Switch off without deleting |

A built-in rule cannot be deleted or rewritten, only switched on or off. None ships with a.cloud. Examples of rules:

* external sharing off: deny `files.share.link`, everyone, always
* guests may not share outside: deny `files.share.link`, group "guests", always

## 3. How existing grants map

| Grant | Becomes |
| --- | --- |
| `users.is_admin` | Site role `admin`, otherwise `user` |
| File permission bits (own 31, or `share_bits`) | Each bit is an action; the role name is only a label. Rules remove bits (deny) or add them (allow) after the SQL has computed the effective bits; a node with no bits stays not found |
| Plugin resource: owner and `plugin_resource_shares` | The actions of the roles the plugin declares |

No access is not found (404), too low is forbidden (403).

## 4. Evaluation order

`Iam::decide(user, action, resource)` looks up the role the person holds and then:

1. **Hidden.** The person holds no role on the resource: not found. Nothing below can change this, so an
   `allow` rule can never reveal something that a missing grant hides.
2. **Role.** The held role includes the action: allowed. Otherwise denied for now.
3. **Allow rules** that are enabled, name the action, match the principal (user, or group by membership) and
   the scope: if the action is `grantable`, it is allowed.
4. **Deny rules**, last: any matching enabled rule whose condition holds denies.

Deny wins: a deny rule overrides the role and every allow rule, whatever the rule ids. Default is deny.
Every step is kept as `Decision.steps`, with the rule id, so the explainer prints what happened.

**Callers** use `iam.require(...)`, or the app's own entry point which calls it. The HTTP layer keeps
the framework's gates for what they fit: `ensure_admin` for `/admin`. They are not a second source.

**Caching.** Roles live in code. Rules are few and are read into an `Arc` snapshot that counts as long as
this server can prove that no right has changed since (`platform-2/fast-calls.md`, one number: 4 seconds).
Without that proof every check reads the rules from the database. A decision itself is not cached, because a grant change must act at once and
the grant lookups are single indexed queries that the app made anyway. Group membership is read only when
a matching rule names a group.

**Listings.** `Gate::lenses` reads the rules snapshot and, as soon as any rule about files is switched on, the person's groups: at most two lookups per listing, and one more for the key of an agent. `FileLens::effective(bits)` then applies the same `resolve` as a check to each entry in memory, so a rule shows in listing flags with no query per entry. File rules cannot be scoped to a node, so the lens needs no node lookups.

**Cost.** A check on a hot path costs the lookup of the role, which the app usually has already, plus nothing for rules (the snapshot is in memory) and one indexed query for group membership only when a matching rule names a group. A listing never asks IAM per entry: file listings read the effective bits from the same SQL as before. Tests count checks and lookups with `Iam::checks_made` and `Iam::lookups_made` (feature `testing`): a 2000 entry listing makes none, and one check costs one lookup of the held role however many rules exist.

## 5. Explainer

All through one code path, so it cannot disagree with the real check:

| Question | Core | Endpoint |
| --- | --- | --- |
| May this person do this to that? Why? | `Iam::explain` | `POST /admin/iam/check` |
| Who can do this to that? | `Iam::who_can` (every account, at most 1000, through `decide`) | `POST /admin/iam/who-can` |
| What can this person do? | `Iam::what_can` (the roles they hold, allowed and denied actions) | `GET /admin/iam/users/{id}/access` |
| Roles and actions | `iam::catalogue` | props of `GET /admin/permissions` |
| Rules | `list_rules`, `create_rule`, `update_rule`, `delete_rule` | `/admin/iam/rules` |

## 6. Audit log

Uses the append-only `audit_events`, same retention and the same page
`/admin/audit?action=iam.`:

| Action | When | Outcome |
| --- | --- | --- |
| `iam.rule.create`, `iam.rule.update`, `iam.rule.delete` | an administrator edits a rule (actor, rule, effect, actions, enabled) | ok |
| `iam.decision.deny` | a rule denied something (actor, action, resource, rule id, reason). Also who demands to administer without being an administrator; that the interface asks whether to show something is not logged. A plain "your role is too low" is not logged: it would flood the log. The first one is written at once; equal ones within a minute become one row with `times`. Who came through a public link is named as the visitor of that link, never as the person who shared it. The request does not wait for the row: at most 1,024 wait in a queue, what does not fit is counted and told as `audit.overflow`, one row per minute at most, and a stop of the server waits up to 3 seconds for them | fail |

## 7. Safeguards

* Only site administrators read or edit rules, explain, and search who can do what.
* `iam.*` actions cannot be given by an allow rule.
* Allow rules widen only what a person already sees; they never open hidden resources.
* Deny conditions only reference roles of the rule's own app. Scopes must exist.
* Built-in rules cannot be deleted.
* The share ceiling: nobody shares more than they hold and more than the rules leave them, and who may
  not read a file shares it with nobody. A rule made later does not end earlier shares to people and
  groups, their own rules judge them; a public link stops as soon as its sharer may no longer read.

## 8. Open

* A rule cannot be scoped to a single file or folder, because a folder rule would have to cover everything
  below it.
* Federation has no transport; its rule only decides the answer to OCS share types 6 and 9.
* Custom roles (stored bundles) and rules on groups of resources.
