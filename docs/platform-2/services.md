# General services for plugins

Status: `notifications`, `search`, `events`, `jobs`, `blobs`, `live`, `directory` and `secrets` are built. `files`, the `http` client and the second version of `http` ingress are not. The exact interfaces are in [interfaces](interfaces/README.md). Order and rules for the interfaces that follow `identity`, `authorization`, `sql`, `config` and `log`.

| Interface | Serves | Decisions |
| --- | --- | --- |
| `http` ingress, second version | Uploads, downloads, public pages | Bodies above 256 KiB arrive as a blob. Public routes are named in the manifest and approved; their calls are anonymous, limited and never reach files, mail or other personal data |
| `blobs` | Attachments, imports, large values | A reference is valid only for the plugin and call that obtained it, or while the plugin keeps it. Keeping counts, so backup and quota cover blobs of every plugin |
| `files` | Attach from and save to Drive | Always with the rights of the current user |
| `events` | Search, reminders, repair after downtime | Durable. An event published inside a transaction exists only if it commits. Delivered at least once, in order per subject, with a cursor per subscriber. Carries ids, never content |
| `jobs` | Imports, reminders, feeds | Schedules in the manifest, one runner across all nodes, retries, service identity |
| `notifications` | Bell and mail | The core applies the recipient's settings. A plugin may notify only people who can see the resource |
| `search` | Entries of plugins | Hits are checked against live rights before they are shown |
| `live` | Open pages | Says that something changed, never what |
| `http` client | Feeds, integrations | Hosts named in the grant. Private networks are refused after name resolution and on every redirect |
| `secrets` | Keys for integrations | Can be set and used, never read back |
| `directory` | Names of people and groups | See access.md |

Contributions to the shell, such as navigation, widgets, search links and tools for assistants, are declared in the manifest and answered by the plugin. The shell does not know who contributes.

## Combinations

Reading all mail and sending to the internet are each reasonable and together a way to copy a company's mail. The administrator sees such combinations named as one risk before approving. A grant for personal data and a grant for free internet access are approved separately, never in one click.

## Measured before the Calendar plugin is written

A month with 2,000 events and 200 repeating series, expanded in the sandbox. If it takes more than twice the native time, or more than 50 ms, expansion becomes part of the DAV port, because it is defined by RFC 4791 anyway.
