# Pages of plugins

Status: pages of installed plugins run on the server.

An author writes React with the components of a.cloud. The code runs in a worker without network, storage, document or session. It describes a tree of components; the core checks the tree and draws it with its own components. Pages therefore look and behave like the core, in dark mode, on phones and with a screen reader, and change together with it.

## Decisions

| Question | Decision |
| --- | --- |
| Where does code of a plugin run? | Only in a worker with an opaque origin and no network. Never in the shell, never as a worker of the core's origin, regardless of who signed it |
| Do official plugins get more? | No. A page that needs more shows what is missing in `ui`; that is added there for everyone |
| How do data and changes flow? | Inertia. The handler returns props, a change is an Inertia visit the core makes on the plugin's own path |
| Interface to the handler | `acloud:page`, separate from `acloud:http`, which stays for APIs and webhooks |
| Rendering | A small own renderer on `react-reconciler`. Remote DOM was rejected: 88 KB gzip against 46 KB, start of the worker 37 ms against 23 ms, and it needed shims for React 19 to run in a worker |
| Entry point of a bundle | The bundle calls `definePlugin({ views, messages })`. It exports nothing |
| Name, icon and navigation | Declared in the manifest (`name`, `icon`, `nav` with label, icon and path). The shell draws them without starting the plugin. Icons are names from a fixed list, paths are inside the plugin |
| Forms and paths | Errors of a form come from the reply to its visit. Paths such as `/` are relative to the plugin |
| Dialogs | The person can always close one, also when the plugin keeps it open. It may appear again with the next update of the plugin |
| Long lists | The core draws only what is in view. Items keep their position and the size of the list for screen readers |
| Own CSS, HTML, or libraries that touch the document | Not possible. A missing component goes into `ui` |
| Free drawing area | Not in version 1. It comes with the first app that needs it and its own security test |
| Panels in other apps | The owner declares the place, the administrator approves each contribution |
| Pages without sign-in | Same model, anonymous caller, stricter limits, approved per route |
| Worker per plugin or per instance | Per plugin and tab. Contributions in different apps receive only an opaque reference |
| Editors | Not part of the first contract. The shell of the editor, input and accessibility stay in the core, the engine runs in the plugin's worker. Needs its own test |
| Versions | One version of the component contract. Within a major version it only grows, checked by `xtask` |
| Where do the components come from? | The package `@a-cloud/ui` of the SDK repository is the only source. The core depends on it as `server/vendor/a-cloud-ui-<version>.tgz`, made with `pnpm pack` there and pinned by the lockfile, until the package is published |

## No fallback in the frame

Code of a plugin never runs in the document of the isolated frame. Tested there, WebRTC sent UDP to an outside server and preconnect or prefetch opened TCP connections in Chromium and WebKit; Firefox showed nothing, which does not prove it is safe. If a browser family does not start a worker inside the frame, plugin pages are limited to component trees made on the server. Loading plugin code into the shell is not a fallback either.

## Limits

- Browsers give no memory limit for a worker. A plugin that grows is ended by the time watchdog or by the browser.
- The digest of a bundle is checked with `crypto.subtle`, which exists only over HTTPS and on localhost. Elsewhere plugin pages do not start.
- DNS prefetch cannot be observed by the test. WebTransport was not tried over HTTPS.

## Files

Files: `POST /apps/{plugin}/uploads?name=` stores one file of up to 64 MiB as a blob that belongs to the person and the plugin, 40 files and 256 MiB waiting at most. A visit names up to 20 of them in `X-Plugin-Files`; the plugin finds them in `visit.files` under the upload id and keeps what it wants, the rest is swept after an hour. A file of `page.files` has a signed address for this viewer that ends after an hour. A thumbnail is served as the file itself so far.

## Still to build on the server

`watch`: nothing updates live yet.

## Accepted when

- A hostile plugin cannot reach the network, storage, session, other apps or core routes in Chrome, Firefox and Safari's engine.
- Page code with React is at most 100 KB compressed, the core grows by at most 30 KB.
- First view at most 200 ms after the response, later ones at most 30 ms more than a page of the core.
- A key press is visible within 16 ms at the 95th percentile, a board with 300 cards repaints within 100 ms.
- No accessibility findings, usable with the keyboard only, back and deep links work.
- A list with a form takes the author at most 30 lines.

## Measured on 2026-12-22

Production build, mock server instead of the core, Playwright builds on one Mac with 10 cores. Load average in brackets. Median / 95th percentile in ms over 12 runs (120 key presses).

| What | Chromium (load 50-54) | Firefox (load 4-9) | WebKit (load 9-13) |
| --- | --- | --- | --- |
| First view, full page load | 153 / 201 | 139 / 142 | 138 / 163 |
| The same for a core page | 369 / 385 | 371 / 388 | 355 / 640 |
| First view after a visit in the app | 77 / 152 | 73 / 96 | 66 / 95 |
| Later view | 12 / 14 | 11 / 27 | 8 / 28 |
| Key press to next frame, plugin field, p95 | 17 | 5 | 5 |
| Key press to next frame, core field, p95 | 17 | 4 | 5 |
| Board with 300 cards, drop with keyboard, p95 | 30 | 33 | 47 |
| Board with 1,000 cards, drop with keyboard, p95 | 34 | 32 | 40 |
| Board with 1,000 cards, drop with pointer, p95 | 31 | 32 | 39 |
| Longest task, 1,000 cards | none over 50 | not measurable | not measurable |

- Core pages take about 310 ms after a visit in the app. The cause is unknown, so the comparison for later views has to be repeated against the real core.
- Under load 45 Firefox needed 590 ms for the first view of a plugin page and 539 ms for a core page. The slowness came from the machine.
- A list with a form takes the author 21 lines.
