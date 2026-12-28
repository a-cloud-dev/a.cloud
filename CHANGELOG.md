# Changelog

## 0.7.2

An update for everyone on 0.7.1, see [what is new](docs/releases/0.7.2.md).

## 0.7.1

The first public version of 0.7, see [what is new](docs/releases/0.7.md). 0.7.0 was never published: with it an app could read wrong characters from the answer of another app.

## [0.6.0](https://github.com/a-cloud-dev/a.cloud/compare/v0.5.3...v0.6.0) (2026-12-22)

A preview for people who write plugins. The apps that used to be built in are not available as plugins yet, so do not update an installation you work with. Export wiki pages and projects first: their pages are gone from this version.

### Features

* Plugins are WebAssembly components in their own sandbox, built on wasmCloud. They are signed, installed from the store, updated and rolled back as a whole, and every call is checked against the rights an administrator gave.
* Plugins have their own database tables, search entries, events, schedules, notifications, live updates, stored files and access rules, and can call each other.
* Plugins bring their own pages, drawn with the components of a.cloud, including file uploads.
* A store with a page and settings for every plugin.

### Removed

* The built-in web pages for Wiki, Projects, Calendar, Contacts, Chat, Meet and Mail. CalDAV, CardDAV, SMTP and IMAP, Matrix and LiveKit signalling stay.
* The editors for documents, spreadsheets, presentations and PDFs, together with templates, live editing and their routes (`/office`, `/editing`), tables, binaries (`OFFICE_BINARY`, `EDITOR_BINARY`), permissions (`office.doc.*`) and the `office` network zone app. Office and PDF files open in the preview or download like any other file. Editors come back as plugins from the store.
* The suite plugin mechanism (`scripts/suite_plugins.py`, `.suite-plugins.json`, `/suite-plugins`, the app switches `disabledApps`). The apps come back as plugins from the store.

## [0.5.3](https://github.com/a-cloud-dev/a.cloud/compare/v0.5.2...v0.5.3) (2026-12-19)


### Features

* extract Projects and Wiki into first-party suite plugins with rich store showcase ([#39](https://github.com/a-cloud-dev/a.cloud/issues/39)) ([5e35ea0](https://github.com/a-cloud-dev/a.cloud/commit/5e35ea0205f6d29c0f346c5cb2d47660c407109f))
* **plugins:** modular Rust/WASM Office engine plugins and E2E registry verification ([#41](https://github.com/a-cloud-dev/a.cloud/issues/41)) ([1af41e3](https://github.com/a-cloud-dev/a.cloud/commit/1af41e38065f685ca29253c6757437c326902c4c))


### Bug Fixes

* **core:** fuse blob unfold streams to prevent post-EOF compression panics ([#43](https://github.com/a-cloud-dev/a.cloud/issues/43)) ([dc49837](https://github.com/a-cloud-dev/a.cloud/commit/dc498372704d18308220db05531befdfb9b26931))

## [0.5.2](https://github.com/a-cloud-dev/a.cloud/compare/v0.5.1...v0.5.2) (2026-12-19)


### Features

* add plugin core, Wasmtime AOT runtime, signed acpkg store, and EventBus hot-reload (M2) ([cce92cc](https://github.com/a-cloud-dev/a.cloud/commit/cce92cc717883ac9d4862c08064be5e4824dfddc))
* add scalable cluster roles, S3 blobs, EventBus, and native network zones (M1) ([01623a6](https://github.com/a-cloud-dev/a.cloud/commit/01623a63d4c316d181157d347d3b84f016c07c5d))
* **deploy,plugins:** add signed plugin registry schema, enterprise multi-zone compose and Helm chart ([d787a81](https://github.com/a-cloud-dev/a.cloud/commit/d787a81ce0896f696a211de4125960874173cd9a))
* **deploy,plugins:** signed registry schema & enterprise multi-zone deploy templates (M5) ([f6308d4](https://github.com/a-cloud-dev/a.cloud/commit/f6308d45580a257cf557f19a07d230182e053137))
* plugin core, Wasmtime AOT runtime, signed acpkg store, and EventBus hot-reload (Milestone 2) ([f0f2286](https://github.com/a-cloud-dev/a.cloud/commit/f0f2286fdfa55637e53bd847e6614e9b591aecc8))
* **plugins,ai:** add 3-tier plugin UI slots, materialized links, SSE AI streaming and rich AiBlocks ([0d08e74](https://github.com/a-cloud-dev/a.cloud/commit/0d08e746d74d4a58e0af0a367f23efecced625a2))
* **plugins,ai:** suite extension points, 3-tier plugin UI & AI rich blocks (M3) ([2e69e27](https://github.com/a-cloud-dev/a.cloud/commit/2e69e27e7fdc6ef198d768c614f540fd5564da73))
* **plugins:** acloud-plugin CLI/SDK & 3 lighthouse plugins (M4) ([863e529](https://github.com/a-cloud-dev/a.cloud/commit/863e5294b0c21addce4cb15b5a41a8dc5b64e88e))
* **plugins:** add a lightweight CLI and rebuild local packages on save ([df02a6f](https://github.com/a-cloud-dev/a.cloud/commit/df02a6ffb003a23f1aee7046ac46060d87111bf5))
* **plugins:** add a lightweight SDK build and local watch mode ([7bd71d4](https://github.com/a-cloud-dev/a.cloud/commit/7bd71d4d1f0a03f684ed90c2b9862e550ea9c072))
* **plugins:** add acloud-plugin CLI/SDK and 3 signed lighthouse plugins ([547da42](https://github.com/a-cloud-dev/a.cloud/commit/547da42f333b07a0995cf221cba5222e230d14c8))
* scalable cluster roles, S3 blobs, EventBus, and native network zones (Milestone 1) ([28cbe74](https://github.com/a-cloud-dev/a.cloud/commit/28cbe74dc9f7eb8aa70a0e72e057434266e88994))


### Bug Fixes

* **core,plugins,deploy:** restore seeded zone tables, upgrade wasmtime 51 and update org image refs ([#37](https://github.com/a-cloud-dev/a.cloud/issues/37)) ([b9187f7](https://github.com/a-cloud-dev/a.cloud/commit/b9187f7b4e1c9591fa01c02198b99e918c0ba5b5))


### Performance

* parallelize chat, projects, wiki, admin queries, split calendar/wiki bundles, and fix CI ([#28](https://github.com/a-cloud-dev/a.cloud/issues/28)) ([59717ee](https://github.com/a-cloud-dev/a.cloud/commit/59717eeb30ac6883c4d49d666efb30feb8f00abc))

## [0.5.1](https://github.com/HenrySchwerdt/a.cloud/compare/v0.5.0...v0.5.1) (2026-12-19)


### Features

* subtle resizable sidebars, unified editor overflow, and semantic releases ([#23](https://github.com/HenrySchwerdt/a.cloud/issues/23)) ([be1c893](https://github.com/HenrySchwerdt/a.cloud/commit/be1c8936b24dc13a01cf1dd70e463e63252ac47e))


### Performance

* harden security, parallelize backend queries, cut frontend bundles, and fix db image ([#24](https://github.com/HenrySchwerdt/a.cloud/issues/24)) ([bbf1547](https://github.com/HenrySchwerdt/a.cloud/commit/bbf1547559445af47b2c4f3dae3c6f725f3984a2))
