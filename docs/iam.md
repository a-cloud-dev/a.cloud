# Central permissions (IAM)

One place where an administrator understands and controls who may do what, in every app.
The owner's wish: everything in one admin dashboard, well explained, not per app: IAM plus rules.
The backend is `crates/core/src/iam/`, the types are in `crates/api/src/iam.rs`, the endpoints are
`/admin/iam/*` and the dashboard is Admin, Permissions.

## Principle

Core is the single source of truth. A handler never works out access itself. It asks core, core asks
`Iam`. The grants stay where they live (shares, team folders, collections, plugin resources) because they
are data people edit. `Iam` turns a grant into a role, a role into actions, and then applies the rules on top.

## 1. Inventory of decisions

Status: **iam** goes through `Iam`. **mapped** is described in section 3 and keeps its own check.
**open** is not handled.

| App | Decision | Where | Status |
| --- | --- | --- | --- |
| site | Administrator flag (`users.is_admin`) | `migrations/0001_core.sql`, `server/src/http/middleware/admin_only.rs` | iam (site role `admin`, `iam.manage`); the `/admin` middleware stays as the HTTP gate |
| site | First administrator only while no user exists | `crates/core/src/users.rs` | open, bootstrap, not a permission |
| site | OCS admin only | `server/src/http/handlers/nextcloud/groupfolders.rs`, `nextcloud/user.rs` | open |
| files | Permission bits READ, UPDATE, CREATE, DELETE, SHARE on a node, effective rights from ownership, shares and team folders | `crates/core/src/files/mod.rs`, `migrations/0004_effective_rights.sql` | iam for every locked write path (`files::txn::begin_locked`, `granted`), and in every `Files` read that returns entries (`Files::lensed`): the entry's permission bits are what the rules leave, so buttons the rules forbid do not show |
| files | Move, copy and trash need rights on both sides | `crates/core/src/files/relocate.rs`, `files/trash.rs` | mapped |
| files | A share cannot exceed the permissions its creator holds | `crates/core/src/shares/write.rs`, `shares/prune.rs` | mapped (ceiling stays: it is what stops privilege escalation) |
| files | Create a public link, and open one | `crates/core/src/shares/write.rs` `create`, `shares/link.rs` `require_link_allowed` | iam (`files.share.link`). Opening evaluates the link's creator, so a rule that turns external sharing off, or bars a guest group, also closes the links that already exist (they answer not found) |
| files | Share with another server (OCS share types 6 and 9) | `server/src/http/handlers/nextcloud/shares.rs` | iam (`files.share.federated`). No federation transport exists yet, so the rule only decides between 403 and the unknown-type answer |
| office | Open and save a document, workbook or presentation | `server/src/http/handlers/office_editors.rs`, `server/src/support/office_save.rs` | iam (`office.doc.view`, `office.doc.comment`, `office.doc.edit`, evaluated on the file node with its effective bits) |
| files | Team folders: access is shares to groups, so it is the file bits above; purge needs the account to be deleted | `crates/core/src/teams/write.rs` | iam through the file bits; the purge condition is a lifecycle rule, not a permission |
| files | Locks held by someone else | `crates/core/src/locks.rs` | open, not a permission |
| calendar, contacts | Collection role busy < view < edit < manage < owner | `crates/core/src/collections/roles.rs` | iam (`collections.items.read`, `collections.items.write`, `collections.sharing.manage`) through `Access.grants` and `Target.grants`; listings and DAV still read the role |
| calendar, contacts | Sharing: who may grant what | `crates/core/src/collections/sharing.rs` | iam for the right to manage; the hierarchy between roles (nobody grants more than they hold) stays as the ceiling |
| calendar | Masked events refuse writing, scheduling guard | `crates/core/src/calendar/service.rs` | open |
| contacts | Address book owner only | `crates/core/src/collections` | open |
| chat | Room membership view and power levels | `crates/core/src/chat/room.rs`, `chat/state.rs` | open: Matrix owns it; the actions are in the catalogue for the explainer only |
| mail | Mailbox access per account | `crates/mail` | actions and roles in the catalogue (`mail.mailbox.*`) |
| plugins | Resources of a plugin: owner, shares, rules | `crates/core/src/iam/plugin/` | iam, see `docs/platform-2/access.md` |

## 2. Model

**Principals.** A user or a group. A person acts with their own id. Group membership comes from
`group_members`. Rules may name a user or a group; grants keep naming both as before.

**Resources.** `kind` and `id`:

| Kind | App | Notes |
| --- | --- | --- |
| `system` | site | The whole cloud. Holds site-wide actions such as creating links and managing rules |
| `collection` | calendars, contacts | One calendar or address book (`dav_collections.id`) |
| `node` | files, office | One file or folder. A rule applies to the app, not to one node |
| `room`, `mailbox` | chat, mail | Reserved; the app resolves the grant itself and passes it with `require_held` |
| `plugin` | plugins | A resource of a kind that a plugin declares in its manifest |

A kind belongs to exactly one **ladder**: the ordered roles of its app.

**Actions.** A dotted id per app, for example `files.share.link`, `files.node.read`, `office.doc.edit`,
`collections.items.write`, `iam.manage`; actions of a plugin are `plugin:<plugin>:<kind>:<action>`. The
built-in list is `iam::catalogue::ACTIONS`, each with a plain sentence for the dashboard.
`grantable = false` marks actions a rule may never give out (`iam.manage`).

**Roles.** A role is a bundle of actions at one level of a ladder. They are built in, per app:

| Ladder | Roles (low to high) |
| --- | --- |
| site | `user`, `admin` |
| collections | `busy`, `view`, `edit`, `manage`, `owner` |
| files | `viewer`, `editor`, `full` (named from the permission bits; the bits themselves decide) |
| chat | `member`, `moderator` |
| mail | `reader`, `sender`, `owner` |

A person holds a role on a resource because a grant says so; the grant tables are unchanged. Custom roles
are not part of this step; the catalogue is code so the dashboard can explain it and a release cannot
silently change it.

**Rules.** Stored in `iam_rules` (migration 0800), edited by site administrators only:

| Field | Meaning |
| --- | --- |
| effect | `allow` or `deny` |
| actions | One to 32 actions of one app |
| principal | Everyone, or one user, or one group |
| scope | Everything of that app, or one resource of a plugin |
| condition | `always`, or `role_below(role)`: the person's role on the resource is lower than `role` (deny rules only) |
| enabled | Switch off without deleting |

Built-in rules cannot be deleted or rewritten, only switched on or off. Examples of rules:

* external sharing off: deny `files.share.link`, everyone, always
* guests may not share outside: deny `files.share.link`, group "guests", always

## 3. How existing grants map

| Grant | Becomes |
| --- | --- |
| `users.is_admin` | Site role `admin`, otherwise `user` |
| File permission bits (own 31, or `share_bits`) | Each bit is an action; the role name is only a label. Rules remove bits (deny) or add them (allow) after the SQL has computed the effective bits; a node with no bits stays not found |
| Collection role `busy`..`owner` | Held collection role 1-5 |
| Plugin resource: owner and `plugin_resource_shares` | The actions of the roles the plugin declares |

No access is not found (404), too low is forbidden (403).

## 4. Evaluation order

`Iam::authorize(user, action, resource, held)`:

1. **Hidden.** The person holds no role on the resource: not found. Nothing below can change this, so an
   `allow` rule can never reveal something that a missing grant hides.
2. **Role.** The held role includes the action: allowed. Otherwise denied for now.
3. **Allow rules** that are enabled, name the action, match the principal (user, or group by membership) and
   the scope: if the action is `grantable`, it is allowed.
4. **Deny rules**, last: any matching enabled rule whose condition holds denies.

Deny wins: a deny rule overrides the role and every allow rule, whatever the rule ids. Default is deny.
Every step is kept as `Decision.steps`, with the rule id, so the explainer prints what happened.

**Handlers** call `iam.require(...)`, or the app's own entry point which calls it. The HTTP layer keeps
the framework's gates for what they fit: `ensure_admin` for `/admin`. They are not a second source.

**Caching.** Roles live in code. Rules are few and are read into an `Arc` snapshot that is reused for two
seconds. A write through `Iam` clears the snapshot of this process at once; another process picks the
change up within two seconds. A decision itself is not cached, because a grant change must act at once and
the grant lookups are single indexed queries that the app made anyway. Group membership is read only when
a matching rule names a group.

**Listings.** `Iam::file_lens(user)` reads the rules snapshot and, only if a rule names a group, the person's groups: at most two lookups per listing. `FileLens::effective(bits)` then applies the same `resolve` as a check to each entry in memory, so a rule shows in listing flags with no query per entry. File rules cannot be scoped to a node, so the lens needs no node lookups.

**Cost.** A check on a hot path costs the lookup of the role, which the app usually has already, plus nothing for rules (the snapshot is in memory) and one indexed query for group membership only when a matching rule names a group. A listing never asks IAM per entry: file listings read the effective bits from the same SQL as before. Tests count checks and lookups with `Iam::checks_made` and `Iam::lookups_made` (feature `testing`): a 2000 entry listing makes none, and one check costs one lookup of the held role however many rules exist.

## 5. Explainer

All through one code path, so it cannot disagree with the real check:

| Question | Core | Endpoint |
| --- | --- | --- |
| May this person do this to that? Why? | `Iam::explain` | `POST /admin/iam/check` |
| Who can do this to that? | `Iam::who_can` (every account, at most 1000, through `decide`) | `POST /admin/iam/who-can` |
| What can this person do? | `Iam::what_can` (the roles they hold, allowed and denied actions) | `GET /admin/iam/users/{id}/access` |
| Roles and actions | `iam::catalogue` | `GET /admin/iam/catalogue` |
| Rules | `list_rules`, `create_rule`, `update_rule`, `delete_rule` | `/admin/iam/rules` |

## 6. Audit log

Uses the existing append-only `audit_events` (migration 0102), same retention and the same page
`/admin/audit?action=iam.`:

| Action | When | Outcome |
| --- | --- | --- |
| `iam.rule.create`, `iam.rule.update`, `iam.rule.delete` | an administrator edits a rule (actor, rule, effect, actions, enabled) | ok |
| `iam.decision.deny` | a rule denied something (actor, action, resource, rule id, reason). A plain "your role is too low" is not logged: it would flood the log | fail |

## 7. Safeguards

* Only site administrators read or edit rules, explain, and search who can do what.
* `iam.*` actions cannot be given by an allow rule.
* Allow rules widen only what a person already sees; they never open hidden resources.
* Deny conditions only reference roles of the rule's own app. Scopes must exist.
* Built-in rules cannot be deleted.
* The share ceiling (nobody shares more than they hold) is kept as it is.

## 8. Open

* DAV collection listings and the collection role flags still derive from the role, not from the grants.
* A rule cannot be scoped to a single file or folder, because a folder rule would have to cover everything
  below it.
* Chat stays on Matrix power levels (owner's decision): its actions are in the catalogue for the explainer
  only, and rooms are not an IAM resource. Mail delegation does not exist in the mail crate.
* Federation has no transport; its rule only decides the answer to OCS share types 6 and 9.
* The sharing role hierarchy of collections stays as it is: it is the ceiling that stops escalation.
* Custom roles (stored bundles) and rules on groups of resources.
