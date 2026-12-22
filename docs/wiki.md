# Wiki

A team knowledge base in the suite. Spaces hold page trees; pages are document-model JSON with versions, comments, labels and restrictions.

## Layout

| Part | Path |
| --- | --- |
| Domain and SQL | `crates/core/src/wiki/`, migration `0700_wiki.sql` |
| Contract | `crates/api/src/wiki.rs`, `wiki_requests.rs`, `routes.toml` |
| HTTP | `server/src/http/handlers/wiki_*.rs`, `server/src/routes/wiki.rs`, `server/src/support/wiki_views.rs` |
| Frontend | `server/resources/js/features/wiki/`, `pages/wiki/`, `layouts/WikiLayout.tsx` |
| Shared editor parts | `server/resources/js/ui/RichText/`; `features/richtext/` adds our texts and searches |

## Permissions

Roles rank view < comment < edit < admin. `wiki_space_role` resolves the space role from grants (user or group, public spaces give view to members). `wiki_page_role` applies page restrictions recursively down the tree: a restricted page and its descendants are reachable only by the listed grantees and space admins. Core is the single source of truth; handlers ask core and never re-derive access.

## Content

Pages store the document model as JSON. Edits go to a per-user draft (`PUT /wiki/pages/{id}/draft`, throttled); publishing creates a version and answers 412 when the base version is stale. History shows block diffs and restores. Page links are link marks to `/wiki/pages/{id}` and feed the backlinks table. Search uses a generated `tsv` column.

The editor is `ui/RichText`, which owns its ProseMirror engine. `features/richtext` is a thin module around it: it passes the texts, the searches for people, pages, files and issues, and the links of child pages.

## Framework features

Used: validation (`Valid<T>` inputs), rate limiting (`Throttle` on draft and comment routes), scheduling (trash purge on the `sweep-storage` tick), Inertia, sessions, CSRF, auth.

Not used: events, listeners and notifications (notices are written by core into `identity.notices`, the in-app channel all suites share); queues (no slow work until exports exist); authorization policies (core owns the role SQL); pagination (search is capped at 50 hits, the tree loads lazily).

## Attachments, export and Today

Attachments are stored in the existing blob storage and are bound to a page. Reading, downloading and deleting follow the page role, so a restricted page hides its attachments from everyone else. A cover can be an attachment (`attachment:{id}`). Export to DOCX goes through `crates/office`. Export to PDF and the Today card use the endpoints listed in `docs/feature-map.toml` under `wiki.export` and `wiki.home_today`.

## Interface

The wiki runs in the suite shell. `WikiLayout` portals the navigation into the shell sidebar, list screens use `ui/Page`, the search field is `SearchField`, the active tree row is neutral grey, and the editor styles (lists, tables, panels, status labels) use the theme tokens with signals only for panel kind, status colour and comment anchors.

## Confluence parity gaps

Present: spaces with roles, page tree with drag and drop, templates, labels, restrictions, versions with diff and restore, inline and page comments, mentions, page links with backlinks, search with filters, favourites, watching, reactions, trash and archive, copy and move, export.

Missing, roughly by importance:

| Gap | Note |
| --- | --- |
| Real-time co-editing | Drafts are per person; Confluence merges live edits |
| Macros beyond panels, expand, code, TOC and child list | No Jira issue list, include page, page properties report, roadmap, gallery |
| Blueprints with variables | Built-in templates are static documents |
| Page tree bulk operations | No bulk move, restrict or label |
| Space permissions at anonymous or public-link level | Only users and groups |
| Version comparison between any two versions | Only a version against its predecessor |
| Draft sharing and review workflows | No approvals or reviewers |
| Analytics | Only a reader count per page |
| Import | No Word, HTML or Confluence import |
| Whole-space export | Pages export one by one |
| Attachment versions and previews | Attachments have one version and no inline preview of Office files |
| Comment reactions and suggestions | Comments are plain text |
| Notification rendering for `wiki_*` kinds | Notices are written but not rendered richly |
| Page layouts with columns and sections | Single column documents |
| Whiteboards and databases | Not planned |
