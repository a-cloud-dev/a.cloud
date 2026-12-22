# Projects

Project and issue tracking in the suite: projects with a key, issues numbered `WEB-123`, workflows, boards, sprints, a query language, reports and a roadmap.

## Layers

| Layer | Where |
| --- | --- |
| Domain, SQL, query language | `crates/core/src/projects/` |
| JSON types | `crates/api/src/projects*.rs`, routes in `crates/api/routes.toml` |
| Handlers, policy, ticks | `server/src/http/handlers/project*.rs`, `server/src/policies/`, `server/src/console/reminders.rs` |
| Interface | `server/resources/js/features/projects/`, pages in `pages/projects/` |
| Rich text | `server/resources/js/ui/RichText/`, reached through the thin module `features/richtext` |

## Rules that hold everywhere

- Every core function takes the acting user and filters by `project_role(user, project)`. A project the person cannot see answers 404 in pages, search, links, mentions, boards and reports.
- Roles are viewer, member and administrator, for people and for groups. Viewers cannot edit. The HTTP layer checks the role again through `ProjectPolicy`.
- Issue keys come from `UPDATE projects SET issue_counter = issue_counter + 1`, so they stay unique under concurrency.
- Rank is a base-62 string between two neighbours, computed with the project row locked.
- Descriptions and comments are ProseMirror documents (`DocNode`), stored as `jsonb` with a plain-text column for search and mentions.
- The query language has a hand-written lexer and parser. The compiler only emits `push_bind` parameters. Limits: 2000 characters, 300 tokens, depth 16, 100 values per list, 4 sort fields, 200 results per page.

## Framework features in use

Policies and `authorize` (project permissions at the HTTP layer), ticks (`project-reminders` sends due-date notices through `remind_due`), query structs, Inertia pages and partial reloads.

Not used, with the reason:

- Events and listeners: history, watchers and notices are written in the same transaction as the change. An event after the commit would lose that atomicity.
- A queue worker: `QUEUE_CONNECTION` is fixed to `sync` in `server/src/app.rs`, so a dispatched job runs in the request that dispatched it and needs no jobs table. Rules use the framework job `RunRules` (`server/src/jobs/`), so a `database` or `redis` connection moves them to a worker without code changes. Bulk edits are still capped and run inline.
- Validation requests and rate limiting on the JSON bodies: the bodies are read with serde because `Valid<T>` trims and nulls strings, which would damage rich text and the null-versus-absent patches. Core validates and tests assert the 422 codes. The route middleware still applies the general limits.

## Dashboards, automation, import

- Dashboards: every person has one dashboard of up to 20 gadgets at `/projects/dashboard`. A gadget is an issue list or a count grouped by status, priority, assignee or type over any query. Gadgets run the normal query compiler as the viewer, so they never show hidden projects. A broken query shows its message inside the gadget.
- Automation: administrators add up to 50 rules per project. A rule runs when an issue is created or moved into a status (or any status) and then assigns, sets the priority, adds a label or comments. It runs as the administrator who made the rule and is skipped if that person lost the right to edit. Rule actions never trigger rules, so rules cannot loop.
- CSV: `POST /projects/{project}/import` takes `{csv}` of at most 1 MiB and 1000 rows with the columns Summary (required), Type, Priority, Labels, Points and Due, and reports the rows it skipped. `GET /projects/export?q=` writes up to 200 results of a query; cells that start with `=`, `+`, `-`, `@`, tab or CR get a leading apostrophe against formula injection.
- Groups: the settings list people and groups who are not yet members (`GET /projects/{project}/candidates`, administrators only), and a group member gets the group's role.
- Today and global search: `GET /home` carries the six most urgent open issues assigned to the person. `GET /search` finds issues through the unified search index (`Kind::Issue`), filtered by project membership.

## Gaps against Jira

| Gap | Today | Next step |
| --- | --- | --- |
| Releases and versions | Versions have start and release dates, a description, released and archived states, and the releases page shows progress and links to the issues of a version (`fixVersion = "name"`) | Release notes generated from issues, "affects version" separate from "fix version" |
| Custom fields | Per-project fields of type text, number, date and select, shown on the issue | Field contexts per issue type, required fields on transitions, multi-select and user fields, use in the query language and in list columns |
| Time tracking | Original and remaining estimate, and a work log per issue whose entries lower the remaining estimate | A worklog report and timesheet export, editing an entry |
| Workflows | Statuses with categories that administrators rename and recategorise, and a matrix of allowed moves | Transition screens, conditions and validators, post functions, resolution on transition |
| Dashboards | One personal dashboard | Several named dashboards, sharing with people and groups, drag and drop layout, more gadgets (created vs resolved, sprint burndown, pie charts) |
| Automation | Created and moved triggers, four actions | More triggers (field changed, comment added, due date), conditions, branching, scheduled rules, an audit log of rule runs |
| Boards | Scrum and Kanban boards with swimlanes by assignee, priority, epic | Saved board filters, WIP limits that block, a column per sprint backlog, quick filters configured per board |
| Permissions | Viewer, member, administrator per project | Permission schemes, issue security levels, per-field permissions |
| Notifications | In-app notices, due reminders | Notification schemes, email digests, per-person preferences |
| Issue types | Epic, story, task, bug and subtask with a hierarchy of three levels | Issue type schemes per project and moving issues between projects |
| Attachments and links | Files from the cloud, issue links of four kinds | Link types per instance, remote links, clone and move issue |
| Reports | Burndown, velocity, cumulative flow, created vs resolved | Control chart, sprint report page, version report, epic report |
| Integrations | MCP server, Nextcloud-style file links | Webhooks, a REST API for issues with tokens, development panel with commits |

## Status

Done and proven by a test: see the `projects.*` entries of `docs/feature-map.toml`.
