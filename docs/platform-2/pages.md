# Pages of plugins

Status: direction decided, proof of concept not finished.

An author writes React with the components of a.cloud. The code runs in a worker without network, storage, document or session. It describes a tree of components; the core checks the tree and draws it with its own components. Pages therefore look and behave like the core, in dark mode, on phones and with a screen reader, and change together with it.

## Decisions

| Question | Decision |
| --- | --- |
| Where does code of a plugin run? | Only in a worker with an opaque origin and no network. Never in the shell, never as a worker of the core's origin, regardless of who signed it |
| Do official plugins get more? | No. A page that needs more shows what is missing in `ui`; that is added there for everyone |
| How do data and changes flow? | Inertia. The handler returns props, a change is an Inertia visit the core makes on the plugin's own path |
| Interface to the handler | `acloud:page`, separate from `acloud:http`, which stays for APIs and webhooks |
| Rendering | An existing package (Remote DOM) if size and typing speed pass the test, otherwise a small own renderer |
| Own CSS, HTML, or libraries that touch the document | Not possible. A missing component goes into `ui` |
| Free drawing area | Not in version 1. It comes with the first app that needs it and its own security test |
| Panels in other apps | The owner declares the place, the administrator approves each contribution |
| Pages without sign-in | Same model, anonymous caller, stricter limits, approved per route |
| Worker per plugin or per instance | Per plugin and tab. Contributions in different apps receive only an opaque reference |
| Editors | Not part of the first contract. The shell of the editor, input and accessibility stay in the core, the engine runs in the plugin's worker. Needs its own test |
| Versions | One version of the component contract. Within a major version it only grows, checked by `xtask` |

## Fallback

If one browser family does not start a worker inside the isolated frame, the code runs in the isolated frame itself with the same protocol. If that cannot keep the network closed either, plugin pages are limited to component trees made on the server. Loading plugin code into the shell is not a fallback.

## Accepted when

- A hostile plugin cannot reach the network, storage, session, other apps or core routes in Chrome, Firefox and Safari's engine.
- Page code with React is at most 100 KB compressed, the core grows by at most 30 KB.
- First view at most 200 ms after the response, later ones at most 30 ms more than a page of the core.
- A key press is visible within 16 ms at the 95th percentile, a board with 300 cards repaints within 100 ms.
- No accessibility findings, usable with the keyboard only, back and deep links work.
- A list with a form takes the author at most 30 lines.
