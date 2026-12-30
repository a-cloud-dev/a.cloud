# Changelog

## [0.8.4](https://github.com/a-cloud-dev/a.cloud/compare/v0.8.3...v0.8.4) (2026-12-30)

### Security

Please update. 0.8.4 comes out of an audit of sign-in, rights, files, apps and deployment.

* Wrong passwords have one limit per account across the web, WebDAV and the Nextcloud interface. A stranger cannot lock you out of places and browsers you already use.
* Wrong second-factor codes have a limit per day, and you are told about them.
* Whatever opens a way in, and whatever cannot be taken back, asks for the password again.
* A public link asks again after its password changed, and wrong guesses are counted.
* Another website cannot write through the Nextcloud interface.
* An app without the right to the directory names only people it already met, and gives things only to them.
* A removed app loses the files it was given.
* An agent sees only names it was granted.
* Pictures of files are drawn in a separate, confined process.
* No export contains a cell that a spreadsheet runs as a formula.

### Features

* with an app that needs it, such as an org chart, people have a job title and a department, also from single sign-on and in the import of people; without one nothing of it is shown
* a button in one app opens a filled form in another; nothing is sent before you save
* an app may read all your files of a kind, such as PDFs, after you agree; you can take it back at any time under "Account → Files in apps"
* administrators hand over or delete what apps keep of a person who is gone
* apps bring files of their own in their package

### Bug Fixes

* installing, updating and removing large apps no longer breaks off after 30 seconds
* deleting a person who cannot be deleted in time leaves the account whole and says so
* old versions of apps are cleared up every hour

### Before you update

* The large file with all servers (`docker-compose.enterprise.yml`) now needs `NATS_PASSWORD`.
* A store for files over plain http needs `S3_ALLOW_HTTP=true`.
* `create-user --password` is gone. Use `--password-stdin`.
* Changing the address of the AI service removes the saved key. Enter it again.
* Rolling back an app works to the version before, not up to five versions back.
* Versions of apps stored before this update stay until the app is removed.

## [0.8.3](https://github.com/a-cloud-dev/a.cloud/compare/v0.8.2...v0.8.3) (2026-12-29)


### Security

Please update. Both faults are in 0.8.2 and earlier.

* An installed app with the right to files could give itself any file or folder of the person who opened it, without that person choosing one. Look at "Account → Files in apps" for anything you did not give yourself, and take it back there.
* Whoever could edit a shared or team folder could move files out of it and keep them, with all earlier versions. Now they get a copy, and the original lies in the bin of its owner.

### Features

* apps can keep keys, for each connection and for each person, and sign in at other servers without ever seeing the key
* apps settle what a person who is gone leaves behind: it is handed over, cleared or listed
* the main key of the server can be changed; every stored secret is sealed anew at the start (`setup.sh new-key`)

### Bug Fixes

* a passkey is kept when another request ends while it is made ([4cede34](https://github.com/a-cloud-dev/a.cloud/commit/4cede348376791e47b4708d2537dc90eed5a1f89))
* many open sign-ins of clients no longer lock out new ones ([dd10b7c](https://github.com/a-cloud-dev/a.cloud/commit/dd10b7c2efba9e75bc67c8bef778bb14fdafe4b4))
* **security:** an app can no longer give itself files ([f165a12](https://github.com/a-cloud-dev/a.cloud/commit/f165a128106f4cd4042ca78fb931022fb9df3808))
* **security:** what is taken out of a share stays with its owner ([f5a5b3c](https://github.com/a-cloud-dev/a.cloud/commit/f5a5b3cb818dfde1088bd64576cd82dd4a616c2d))
* a withdrawn right to keep keys stays withdrawn when an update no longer asks for it
* what is removed leaves no text in the search
* the trail names who sealed the stored secrets ([21bf4b7](https://github.com/a-cloud-dev/a.cloud/commit/21bf4b708b9adb5ab8ce002177cefcde014fc505))

## [0.8.2](https://github.com/a-cloud-dev/a.cloud/compare/v0.8.1...v0.8.2) (2026-12-29)


### Features

* **plugins:** moments, pages of a list, new choices and surfaces as high as their content ([c504f2b](https://github.com/a-cloud-dev/a.cloud/commit/c504f2b36e863b7be827c246ca9147d50c823cdb))
* **plugins:** support wrapping titles, fitted selects and the first row after paging ([82ef8a4](https://github.com/a-cloud-dev/a.cloud/commit/82ef8a422abb5415ad0918854ddd5710cf97051a))
* **site:** build the documentation with Astro Starlight and Pagefind ([944b472](https://github.com/a-cloud-dev/a.cloud/commit/944b4721226c4381ce871dcc83292f3dc6090f9b))


### Bug Fixes

* a key the browser does not keep leaves no record and no cookie ([aced7a5](https://github.com/a-cloud-dev/a.cloud/commit/aced7a585e4825141c2935e3d98212b8fe849663))
* a request carries no key once an app may no longer keep keys ([7cd3824](https://github.com/a-cloud-dev/a.cloud/commit/7cd382481363a98c852e09d6cdbb33125ed80053))
* a withdrawn right to keep keys stays withdrawn when an update no longer asks for it ([7f7d202](https://github.com/a-cloud-dev/a.cloud/commit/7f7d202fb62634137e9da3f2514f8ec79757b6e1))
* an app that loses its right keeps what it stored on devices, and removing it says that this is lost ([23829b0](https://github.com/a-cloud-dev/a.cloud/commit/23829b02c633c099f6d47e001e1b814f8aedc0cd))
* files an app keeps stay when the account that uploaded them is deleted ([29eca17](https://github.com/a-cloud-dev/a.cloud/commit/29eca170eb9fd93a8bf2084f7a91c270e187d4ea))
* **store:** apps with the parts of kit 0.139 ask for a.cloud 0.8.2 ([22c79f5](https://github.com/a-cloud-dev/a.cloud/commit/22c79f5d95eacfde411440d9a90d3d2deb13494e))
* **web:** close time suggestions while typing and preserve IME composition ([20c5338](https://github.com/a-cloud-dev/a.cloud/commit/20c533838bcb98a518d63c7ff0058933e9c011cd))
* **web:** hand automatic focus to the frame window before the editor ([30b6f08](https://github.com/a-cloud-dev/a.cloud/commit/30b6f08475df4282611baad6b105cabfcdef272f))


### Refactoring

* **site:** remove the old documentation templates ([5239888](https://github.com/a-cloud-dev/a.cloud/commit/52398887727457646b7c54074f8d621664f734dc))

## [0.8.1](https://github.com/a-cloud-dev/a.cloud/compare/v0.8.0...v0.8.1) (2026-12-28)


### Bug Fixes

* **store:** a new server fills its own App Store and installs apps one after another ([b6608fb](https://github.com/a-cloud-dev/a.cloud/commit/b6608fba52d52e9c0fb8dce0578e92aa9490ff3d))

## [0.8.0](https://github.com/a-cloud-dev/a.cloud/compare/v0.7.2...v0.8.0) (2026-12-28)


### Features

* **account:** connect a phone with a QR code for the Nextcloud app, other apps in plain words ([23c63b0](https://github.com/a-cloud-dev/a.cloud/commit/23c63b0f42710cc09a1f510f2593a61b26c45c66))
* **admin:** storage is set as a number with a unit, rows can suspend, the version stays on the health page ([fae521d](https://github.com/a-cloud-dev/a.cloud/commit/fae521d435023587c2354a302747785763f32b4c))
* files in S3 through aws-sdk-s3, and events over NATS leave no gap after a lost connection ([66c38a0](https://github.com/a-cloud-dev/a.cloud/commit/66c38a0d07ffda3266ee99adbbd97563517afd9e))
* **files:** move and copy browse folders like a drive, with a path, a new folder and a named target ([90e0909](https://github.com/a-cloud-dev/a.cloud/commit/90e09098e9ee371573ec6d5a0bf821075b91fd97))
* **kit:** pasted files, marks that make room, files as wide as their form, a lone point ([39764be](https://github.com/a-cloud-dev/a.cloud/commit/39764be497ce82d3a25f4dde5bec29a673c8a1ee))
* **kit:** sections that fold, low surfaces, one counter at the way back, files opened from the page ([d7576b7](https://github.com/a-cloud-dev/a.cloud/commit/d7576b7b06173946e7f55750cf4c710b9576025d))
* NATS through async-nats, tokens and dates through packages, and a new key of the store ([180d883](https://github.com/a-cloud-dev/a.cloud/commit/180d8831bfa59cb2691772e54f910375231aa5e8))
* **platform:** an app can ask for the public address of the cloud ([edcb375](https://github.com/a-cloud-dev/a.cloud/commit/edcb3752efd531f96c18972a651d190fb659018d))
* **plugins:** comments with answers, kit 0.132.0 ([b9ba38c](https://github.com/a-cloud-dev/a.cloud/commit/b9ba38c54f6c649a9735b27a8fe598c3c280211e))
* **search:** apps walk through all hits and tell entries apart, -word and phrases count for names ([0bd4c18](https://github.com/a-cloud-dev/a.cloud/commit/0bd4c188e2410b1b2dbd15ba86f3e35c89fe42ae))
* **site:** reference of interfaces and plugin.toml, component pictures, texts tried in the running apps ([a1cab51](https://github.com/a-cloud-dev/a.cloud/commit/a1cab51f78cf080b1b272aca4b2018477c3d4c0a))
* **site:** the guide for everybody, grouped permissions and one app grid ([05da43c](https://github.com/a-cloud-dev/a.cloud/commit/05da43cd92eff53a34ef1a4a4b762596c1655c6a))
* **site:** the official registry, and the newest texts of SDK and apps ([da36095](https://github.com/a-cloud-dev/a.cloud/commit/da360952e30a72b9cffd2aba9dfd8eab05063ba4))
* **site:** the store opens with the registry, the version comes from the release ([322193f](https://github.com/a-cloud-dev/a.cloud/commit/322193fb2b3bfd6768f5775173c01a9f05fcb02a))
* **store:** an app made for a newer a.cloud says which one it needs ([98c9fca](https://github.com/a-cloud-dev/a.cloud/commit/98c9fca756e5643b8fa1663db860ac6fdbdf478d))
* the website is built from the docs, the SDK guide and the apps ([950e138](https://github.com/a-cloud-dev/a.cloud/commit/950e138fdb598e701883e72ff191575147de085b))
* **ui:** files pasted into forms, signs for narrow lists, kit 0.135.0 ([4a0ec71](https://github.com/a-cloud-dev/a.cloud/commit/4a0ec71a1f3b3ce81b2a4efcc233d6f820fc0fdd))


### Bug Fixes

* **admin:** a storage limit that is no number above 0 is refused, never read as no limit ([c3295bb](https://github.com/a-cloud-dev/a.cloud/commit/c3295bbffaeaebd9419c79228141865269975a0f))
* **admin:** suspending sends only the suspension, so nothing else about an account can refuse it; a marked folder stays blue under the pointer ([ff48315](https://github.com/a-cloud-dev/a.cloud/commit/ff483155450c9cf343ab991691d75863eec1bc3c))
* **audit:** what administrators do with apps names address and browser ([904f11e](https://github.com/a-cloud-dev/a.cloud/commit/904f11ef657b527b048eaff91c5beec02b0ff933))
* **ci:** the step for the website starts, the folder of the checkout is not a source of it ([bb9a4d6](https://github.com/a-cloud-dev/a.cloud/commit/bb9a4d6f72fb3e8008fe38418240c46100392544))
* **deploy:** the image knows the folder of the website ([b7a81fd](https://github.com/a-cloud-dev/a.cloud/commit/b7a81fd5fe10a6b76dac9189cc6bdd9039fee54f))
* **files:** a folder marked by one press is where the move or copy goes ([533ca2f](https://github.com/a-cloud-dev/a.cloud/commit/533ca2f8df2071fde852377d068c3cf2258ac981))
* **s3:** a wrong bucket is a failure and not a missing file, proved with Garage ([c28b471](https://github.com/a-cloud-dev/a.cloud/commit/c28b47113ef179ac1bd05838909573ea47fac000))


### Performance

* **web:** an app page fetches the table when it has one ([7989076](https://github.com/a-cloud-dev/a.cloud/commit/7989076eab0fd5dcdb313831dcd30c9d896fa921))


### Refactoring

* **s3:** the store of files speaks through aws-sdk-s3 ([232a3d8](https://github.com/a-cloud-dev/a.cloud/commit/232a3d82ec2167638852a2fef218d012b3d7ac2d))
* the core no longer carries a second tool for apps ([60644b0](https://github.com/a-cloud-dev/a.cloud/commit/60644b0ca47246ebe237dca61d9dd2ce0376c909))


### Miscellaneous

* the SDK and the licence list of 0.8.0 ([b6930a7](https://github.com/a-cloud-dev/a.cloud/commit/b6930a7754eba76439ac0e8a17f40d2b95d956f7))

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
