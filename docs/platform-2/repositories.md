# Repositories

Each repository has one audience and one reason to change. All are in the organisation `a-cloud-dev`.

| Repository | Holds | Audience | May depend on |
| --- | --- | --- | --- |
| `a.cloud` | Core: identity, rights, files, app engine, protocols, administration, app shell, the WIT contracts | Operators, core developers | the components package of `sdk` |
| `sdk` | Rust SDK, the `acloud-plugin` command, the components of a.cloud for pages, the guide | App authors | nothing of ours |
| `plugins` | The official apps, one folder and one version each, with their own tables and pages | App developers | `sdk`, WIT of other apps |
| `registry` | Signed catalog and package metadata | Installations | nothing at build time |

## Direction

`a.cloud` -> `sdk` <- `plugins`. The core never depends on `plugins`, not at build time and not in tests. Tests of the core use small fixture apps of its own.

The contracts belong to the core, which implements them; [interfaces](interfaces/README.md) says where each one is. The components an app page draws with live in `sdk`; the core depends on them as `server/vendor/a-cloud-ui-<version>.tgz`, so every app changes its look together with the core.

## Why the official apps share one repository

They are changed together often, and one developer can run all of them. Each still has its own version, WIT and package, builds alone, and imports nothing from a neighbour's source, only its published WIT. Code that Office and PDF share lies in `kit`. Third-party apps live where their authors want.
