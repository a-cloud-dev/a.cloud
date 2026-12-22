# Repositories

Each repository has one audience and one reason to change.

| Repository | Holds | Audience | May depend on |
| --- | --- | --- | --- |
| `a.cloud` | Core: identity, rights, plugin engine, ports and protocols, administration, app shell, `ui` library | Operators, core developers | `sdk` |
| `sdk` (new) | WIT packages `acloud:platform` and `acloud:http`, Rust SDK, `acloud` command, page SDK with the types of the `ui` library, template, guide, conformance kit | Plugin authors | nothing of ours |
| `plugins` | The official apps, one folder and one version each, with their own WIT, tables and pages | App developers | `sdk`, WIT of other plugins |
| `registry` | Signed catalog and package metadata | Installations | nothing at build time |
| `workspaces` | Declarative bundles of plugins, bindings and roles | Operators | plugin versions |
| `.github` | Organisation profile, shared community files | Visitors | nothing |

## Direction

`a.cloud` -> `sdk` <- `plugins`. The core never depends on `plugins`, not at build time and not in tests. Tests of the core use small fixture plugins of its own. The suite mechanism that compiled Projects and Wiki into the core is removed. `plugins/lighthouse.lock` only pins sources for the public catalog.

## Why the interfaces live in the SDK

They are the contract between two sides that are released separately. A plugin author should not need the core's source, and a change of the contract should be visible as one: the core and each plugin pin a version of `sdk` and raise it on purpose. The core implements the interfaces, it does not own them.

The `ui` library stays in the core because it runs there. Pages of plugins load it at run time and compile against its types from `sdk`, so every app changes its look together with the core.

## Why the official apps share one repository

They are changed together often, and one developer can run all of them. Each still has its own version, changelog, WIT and package, builds alone, and imports nothing from a neighbour's source, only its published WIT. A plugin can therefore move out later without changes. Third-party plugins live where their authors want.

## Changes across repositories

A change of an interface starts in `sdk`, then the core implements it, then plugins use it. `acloud dev --sdk ../sdk` and `cargo xtask ci --sdk ../sdk` build against a local checkout, so that such a change can be tested as a whole before anything is released. Merges happen in that order.

## Move

1. `sdk` starts with the WIT files of `crates/platform/wit` and `crates/api/wit`, and a new Rust SDK.
2. `plugins/packages/sdk` and `plugins/crates/acloud-plugin-sdk` serve the old host. Useful parts move to `sdk`, the rest is deleted with the old host.
3. `crates/plugins` in the core keeps verification of packages. The author's command moves to `sdk`.
4. An `xtask` check refuses a dependency from the core on `plugins`.
